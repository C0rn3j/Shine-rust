//! Console command dispatch handler.

use std::path::Path;
use crate::engine::runtime::{EngineFrameState, MainLoopState};
use super::super::settings::*;
use super::super::*;
use super::*;

impl Sdl3Window {
    pub(super) fn dispatch_console_command(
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
            if verb == "viewsize" && arg.is_empty() {
                self.push_console_line(format_cvar_query("viewsize", self.view_size, "100"));
            } else {
                self.push_console_line(format!("\"viewsize\" is \"{}\"", self.view_size));
            }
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
                        "h" => Some("usemedipack"), "tab" => Some("score"),
                        "f3" => Some("map info"), "f6" => Some("third person"),
                        "left" => Some("turn left"), "right" => Some("turn right"),
                        "up" => Some("look up"), "down" => Some("look down"),
                        "1" => Some("weapon 0"), "2" => Some("weapon 1"), "3" => Some("weapon 2"),
                        "4" => Some("weapon 3"), "5" => Some("weapon 4"), "6" => Some("weapon 5"),
                        "7" => Some("weapon 6"), "8" => Some("weapon 7"), "9" => Some("weapon 8"),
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
        } else if verb == "path" {
            // Original path registration shares the empty callback at 0x100041f0.
            return;
        } else if let Some(arg) = cmd_arg("savegame").or_else(|| cmd_arg("save")) {
            self.handle_savegame(arg);
        } else if let Some(arg) = cmd_arg("loadgame").or_else(|| cmd_arg("load")) {
            self.handle_loadgame(arg, engine_state);
        } else if matches!(verb, "zoomon" | "zoomoff") {
            if let Some(sess) = self.game_session.as_mut().filter(|s| s.local_player().health > 0) {
                sess.presentation.zoom.enabled = verb == "zoomon";
            }
        } else if let Some(arg) = cmd_arg("v_zoomfov") {
            if !arg.is_empty() {
                let Some(value) = arg.parse::<f32>().ok().filter(|v| v.is_finite()) else {
                    self.push_console_line("Usage: v_zoomfov <1-160>");
                    return;
                };
                self.zoom_fov = value.clamp(1.0, 160.0);
                self.push_console_line(format!("\"v_zoomfov\" is \"{}\"", self.zoom_fov));
            } else {
                self.push_console_line(format_cvar_query("v_zoomfov", self.zoom_fov, "22"));
            }
        } else if matches!(verb, "weapon" | "weapnext" | "weapprev") {
            let Some(sess) = self.game_session.as_mut() else {
                self.push_console_line("Not in a map.");
                return;
            };
            let rules = sess.match_state.weapon_rules.clone();
            let p = sess.local_player_mut();
            if p.health <= 0 {
                return;
            }
            let target = if verb == "weapon" {
                let args = crate::engine::runtime::tokenize_console_command(cmd.as_bytes());
                let id = args.get(1).and_then(|arg| std::str::from_utf8(arg).ok()?.parse::<usize>().ok());
                if args.len() != 2 || !id.is_some_and(|i| i < p.owned_weapons.len()) {
                    self.push_console_line("Usage: weapon <0-8>");
                    return;
                }
                id
            } else {
                cycle_owned_weapon_with_ammo(
                    &p.owned_weapons, &p.ammo, p.active_weapon,
                    verb == "weapnext", &rules,
                )
            };
            if let Some(target) = target {
                let ft = self.active_map.as_ref()
                    .map_or(0.033, |map| map.view_weapon_frame_time(p.active_weapon));
                let _ = request_weapon_switch(p, target, ft);
            }
        } else if lower == "clear" {
            self.console_lines.clear();
        } else if let Some(arg) = lower.strip_prefix("hand ") {
            if let Ok(h) = arg.trim().parse::<u8>() && h <= 2 {
                if let Some(ref mut sess) = self.game_session {
                    sess.local_player_mut().weapon_hand = h;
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
                    sess.presentation.v_gun_offset[axis] = val;
                }
                let name = ["v_Gun_X", "v_Gun_Y", "v_Gun_Z"][axis];
                self.cvar_store.insert(["v_gun_x", "v_gun_y", "v_gun_z"][axis].to_string(), val.to_string());
                self.push_console_line(format!("{name} = {val}"));
            }
        } else if lower == "usemedipack" {
            if let Some(ref mut sess) = self.game_session {
                let rules = sess.match_state.weapon_rules.clone();
                let p = sess.local_player_mut();
                if p.medipacks > 0 && p.health > 0 {
                    p.medipacks -= 1;
                    crate::frontend::map_view::apply_medipack_tactical_healing(
                        &mut p.health,
                        100,
                        &mut p.tactical_organ_damage,
                        &mut p.tactical_bleed,
                        &rules,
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
            self.push_console_line(format!("hostname: {}", self.hostname));
            if let (Some(map), Some(sess)) = (&self.active_map, &self.game_session) {
                self.push_console_line(format!("Map: {} ({})", map.name, sess.match_state.task_type));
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
                    &source.path, &source.name, layers, session.match_state.mission_index,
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
                let p = sess.local_player_mut();
                let flag = match verb {
                    "god" => &mut p.god,
                    "notarget" => &mut p.notarget,
                    "fly" => {
                        p.noclip = false;
                        p.velocity = [0.0; 3];
                        &mut p.fly
                    }
                    _ => {
                        p.fly = false;
                        p.velocity = [0.0; 3];
                        &mut p.noclip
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
            let events = if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session)
                && sess.local_player().health > 0
                && sess.match_state.briefing_text.is_none()
                && sess.match_state.match_outcome.is_none()
            {
                let pid = sess.local_player_id;
                let p = sess.match_state.players.get_mut(pid).unwrap();
                p.frags = p.frags.saturating_sub(1);
                p.health = 0;
                let mut ev = Vec::new();
                player_loop::begin_player_death(
                    map,
                    pid,
                    p,
                    self.cam_yaw,
                    false,
                    "MOD1",
                    b"",
                    None,
                    &mut ev,
                );
                Some(ev)
            } else {
                None
            };
            if let Some(ev) = events {
                let cmd = crate::engine::sim::PlayerCommand {
                    aim_yaw_deg: self.cam_yaw,
                    aim_pitch_deg: self.cam_pitch,
                    ..Default::default()
                };
                self.consume_gameplay_events(ev, 0.0, &cmd);
            }
        } else if verb == "give" && lower != "give all" {
            use crate::frontend::map_view::{PickupKind::*, PowerupKind, pickup_spec_for_classname};
            let Some(sess) = self.game_session.as_mut().filter(|s| s.local_player().health > 0) else {
                self.push_console_line("Requires a living player.");
                return;
            };
            let name = lower[4..].trim();
            let Some((_, item)) = pickup_spec_for_classname(name) else {
                self.push_console_line("Usage: give all|<pickup classname>");
                return;
            };
            let sonic_shot_size = sess.match_state.weapon_rules.sonic_shot_size;
            let s = sess.local_player_mut();
            match item {
                Health { amount, overheal } => {
                    s.health = s.health.max((s.health + amount).min(if overheal { 200 } else { 100 }));
                }
                Armor { amount, max_armor } => s.armor = (s.armor + amount).min(max_armor),
                Weapon { weapon_idx, ammo_amount: amount } | Ammo { weapon_idx, amount } => {
                    let weapon = matches!(item, Weapon { .. });
                    s.owned_weapons[weapon_idx] |= weapon;
                    let slot = weapon_ammo_slot(weapon_idx);
                    let grant = if weapon && weapon_idx == 8 { sonic_shot_size } else { amount };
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
            sess.presentation.pickup_hud.notify(item.simple_icon_name());
            self.push_console_line(format!("Granted {name}."));
        } else if lower == "give all" {
            if let Some(ref mut sess) = self.game_session {
                let p = sess.local_player_mut();
                if p.death_cam.is_some() {
                    self.push_console_line("Cannot give items while dead.".to_string());
                    return;
                }
                p.owned_weapons = [true; 9];
                p.ammo = [999, 200, 50, 50, 50, 50, 200, 100, 50];
                p.health = p.health.max(200);
                p.armor = p.armor.max(200);
                p.medipacks = p.medipacks.max(1);
                p.tactical_organ_damage = [0; 4];
                p.tactical_bleed = [0; 4];
                p.tactical_bleed_accum = 0.0;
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
        } else if let Some(arg) = cmd_arg("fraglimit")
            .or_else(|| cmd_arg("pointsofvictory"))
            .or_else(|| cmd_arg("capturelimit"))
        {
            let points = cmd_arg("pointsofvictory").is_some();
            let capture = cmd_arg("capturelimit").is_some();
            let (name, canonical, default) = if points {
                ("pointsofvictory", "PointsOfVictory", "100")
            } else if capture {
                ("capturelimit", "CaptureLimit", "0")
            } else {
                ("fraglimit", "FragLimit", "0")
            };
            let task = self.game_session.as_ref().map(|s| s.match_state.task_type.as_str());
            let point_mode = task.is_some_and(|t| {
                t.eq_ignore_ascii_case("Domination") || t.eq_ignore_ascii_case("Assault")
            });
            let ctf_mode = task.is_some_and(|t| t.eq_ignore_ascii_case("CTF"));
            let applies = if points {
                point_mode
            } else if capture {
                ctf_mode
            } else {
                !point_mode && !ctf_mode
            };
            if !applies {
                self.push_console_line(format!("{name} does not apply to the current mode"));
                return;
            }
            if arg.is_empty() {
                let cur = self.game_session.as_ref().and_then(|s| s.match_state.score_limit).unwrap_or(0);
                self.push_console_line(format_cvar_query(canonical, cur, default));
            } else if let Ok(v) = arg.parse::<i32>() {
                if let Some(sess) = self.game_session.as_mut() {
                    sess.match_state.score_limit = (v > 0).then_some(v);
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
                    .and_then(|s| s.match_state.time_limit_secs)
                    .map_or(0.0, |s| s / 60.0);
                self.push_console_line(format_cvar_query("TimeLimit", cur, "0"));
            } else if let Ok(v) = arg.parse::<f32>() {
                if let Some(sess) = self.game_session.as_mut() {
                    sess.match_state.time_limit_secs = (v.is_finite() && v > 0.0).then_some(v * 60.0);
                }
                self.push_console_line(format!("timelimit set to {} min", v.max(0.0)));
            } else {
                self.push_console_line("Usage: timelimit <minutes>".to_string());
            }
        } else if let Some(arg) = cmd_arg("og_inaccuracy") {
            if arg.is_empty() {
                let cur = self.game_session.as_ref().is_none_or(|s| s.match_state.weapon_rules.og_inaccuracy);
                self.push_console_line(format_cvar_query("og_inaccuracy", u8::from(cur), "1"));
            } else if let Ok(v) = arg.parse::<i32>() {
                let on = v != 0;
                if let Some(sess) = self.game_session.as_mut() {
                    sess.match_state.weapon_rules.og_inaccuracy = on;
                }
                self.push_console_line(format!("og_inaccuracy set to {}", u8::from(on)));
            } else {
                self.push_console_line("Usage: og_inaccuracy <0|1>".to_string());
            }
        } else if let Some(arg) = cmd_arg("color").or_else(|| cmd_arg("cl_color")) {
            if arg.is_empty() {
                if verb == "cl_color" {
                    self.push_console_line(format_cvar_query("cl_Color", self.player_setup.color, "0"));
                } else {
                    self.push_console_line(format!("\"color\" is \"{}\"", self.player_setup.color));
                }
            } else if let Ok(mut val) = arg.parse::<i32>() {
                if verb == "color" && !matches!(val, 1 | 2)
                    && self.game_session.as_ref().is_some_and(|s| is_team_game(&s.match_state.task_type))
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
                sess.local_player_mut().player_model = model.clone();
                let team_game = is_team_game(&sess.match_state.task_type);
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
                    "scr_drawfps" => {
                        self.game_options.show_fps = on;
                        let _ = self.persist_config();
                    }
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
            && matches!(cvar, "cg_blood" | "cg_gibs" | "cg_nomarks" | "cg_noshadows" | "cg_nosplash" | "cg_smoketrail" | "cl_autoswitch" | "cl_identitytarget" | "cg_brasstrail" | "cg_iconitems" | "cl_alwaysrun" | "v_drawgun")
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
                    "cg_brasstrail" => self.brass_trail = on,
                    "cg_iconitems" => self.game_options.simple_items = on,
                    "cl_alwaysrun" => self.game_options.always_run = on,
                    "cl_autoswitch" => self.game_options.auto_switch_weapon = on,
                    "cl_identitytarget" => self.game_options.target_id = on,
                    "v_drawgun" => self.game_options.show_weapon = on,
                    _ => {}
                }
                let _ = self.persist_config();
                self.push_console_line(format!("{cvar} set to {v}"));
            } else {
                self.push_console_line(format!("Usage: {cvar} <0|1>"));
            }
        } else if let Some(arg) = cmd_arg("cg_cartridgecasetime") {
            if !arg.is_empty() {
                let Some(val) = arg.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0) else {
                    self.push_console_line("Usage: cg_cartridgeCaseTime <seconds>".to_string());
                    return;
                };
                self.cartridge_case_time = val;
                self.game_options.shell_ejection = val > 0.0;
                let _ = self.persist_config();
                self.push_console_line(format!("\"cg_cartridgeCaseTime\" is \"{}\"", self.cartridge_case_time));
            } else {
                self.push_console_line(format_cvar_query("cg_cartridgeCaseTime", self.cartridge_case_time, "3.5"));
            }
        } else if let Some((cvar_name, arg)) = cmd_arg("fov")
            .map(|a| ("fov", a))
            .or_else(|| cmd_arg("v_fov").map(|a| ("v_fov", a)))
        {
            if !arg.is_empty() {
                let Some(val) = arg
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && (FOV_MIN as f32..=FOV_MAX as f32).contains(v))
                else {
                    self.push_console_line(format!("Usage: {cvar_name} <{FOV_MIN}-{FOV_MAX}>"));
                    return;
                };
                self.display_settings.fov = val.round() as i32;
                let _ = self.persist_config();
                self.push_console_line(format!("\"{cvar_name}\" is \"{}\"", self.display_settings.fov));
            } else {
                self.push_console_line(format_cvar_query(cvar_name, self.display_settings.fov, "90"));
            }
        } else if let Some(arg) = cmd_arg("cl_crosshairetype") {
            if !arg.is_empty() {
                let Some(val) = arg.parse::<u8>().ok().filter(|v| (0..=12).contains(v)) else {
                    self.push_console_line("Usage: cl_CrosshaireType <0-12>".to_string());
                    return;
                };
                self.player_setup.crosshair_type = val;
                self.persist_player_setup();
                self.push_console_line(format!("\"cl_CrosshaireType\" is \"{}\"", self.player_setup.crosshair_type));
            } else {
                self.push_console_line(format_cvar_query("cl_CrosshaireType", self.player_setup.crosshair_type, "1"));
            }
        } else if let Some(arg) = cmd_arg("cl_name") {
            if !arg.is_empty() {
                let val = arg.trim_matches('"').trim();
                if !val.is_empty() {
                    self.player_setup.name = val.to_string();
                    self.persist_player_setup();
                }
                self.push_console_line(format!("\"cl_Name\" is \"{}\"", self.player_setup.name));
            } else {
                self.push_console_line(format_cvar_query("cl_Name", &self.player_setup.name, "player"));
            }
        } else if let Some(arg) = cmd_arg("cl_model") {
            if !arg.is_empty() {
                let val = arg.trim_matches('"').trim();
                if !val.is_empty() {
                    self.player_setup.model = normalize_player_model_name(Some(val.as_bytes()));
                    self.preferred_player_model = self.player_setup.model.clone();
                    self.persist_player_setup();
                    self.refresh_player_preview();
                }
                self.push_console_line(format!("\"cl_Model\" is \"{}\"", String::from_utf8_lossy(&self.player_setup.model)));
            } else {
                self.push_console_line(format_cvar_query("cl_Model", String::from_utf8_lossy(&self.player_setup.model), "players/soldier"));
            }
        } else if let Some(arg) = cmd_arg("sv_gametype") {
            if !arg.is_empty() {
                let val = arg.trim_matches('"').to_string();
                self.sv_game_type = val.clone();
                if let Some(map) = self.active_map.as_mut() {
                    map.sv_game_type = val;
                }
                self.push_console_line(format!("\"sv_GameType\" is \"{}\"", self.sv_game_type));
            } else {
                self.push_console_line(format_cvar_query("sv_GameType", &self.sv_game_type, "DM"));
            }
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
                self.push_console_line(format!("\"Developer\" is \"{}\"", self.developer_cvar));
            } else {
                self.push_console_line(format_cvar_query("Developer", self.developer_cvar, "0"));
            }
        } else if let Some(arg) = cmd_arg("g_forcerespawn") {
            if !arg.is_empty() {
                let Some(delay) = arg.parse::<f32>().ok().filter(|v| v.is_finite()) else {
                    self.push_console_line("Usage: g_forceRespawn <seconds>".to_string());
                    return;
                };
                self.force_respawn_delay = delay;
                self.push_console_line(format!("\"g_forceRespawn\" is \"{}\"", self.force_respawn_delay));
            } else {
                self.push_console_line(format_cvar_query("g_forceRespawn", self.force_respawn_delay, "0"));
            }
        } else if let Some(arg) = cmd_arg("drop") {
            let msg = self.drop_weapon_command((!arg.is_empty()).then_some(arg));
            self.push_console_line(msg);
        } else if lower == "respawn" || lower == "spawn" {
            if self.game_session.as_ref().is_some_and(|s| s.local_player().death_cam.is_some()) {
                self.push_console_line("Use attack to respawn after the cooldown.".to_string());
                return;
            }
            if let (Some(map), Some(sess)) = (&self.active_map, &mut self.game_session) {
                let team_game = is_team_game(&sess.match_state.task_type);
                let (feet, yaw) = map.select_player_respawn(team_game);
                {
                    let p = sess.local_player_mut();
                    p.feet_pos = feet;
                    p.velocity = [0.0; 3];
                    p.on_ground = false;
                    p.bob_cycle = 0.0;
                }
                sess.presentation.bob_xy_speed = 0.0;
                sess.presentation.previous_view = Default::default();
                sess.presentation.view_origin_spring.reset();
                sess.presentation.view_origin_spring_offset = [0.0; 3];
                sess.presentation.view_weapon_spring.reset();
                self.cam_pos = [
                    feet[0],
                    feet[1],
                    feet[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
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
        } else if self.try_handle_extended_cvar(cmd, engine_state) {
        } else if let Some(line) = self.query_renderer_cvar(&lower) {
            self.push_console_line(line);
        } else if let Some(canonical) = self.try_handle_savegame_cvar(cmd) {
            self.push_console_line(canonical);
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


}
