use super::*;

impl Sdl3Window {
    pub(super) fn diagnostic_command(&mut self, verb: &str, arg: &str) -> Result<(), String> {
        if matches!(verb, "statmem" | "clearcache") {
            let bytes: usize = self.sfx.cache.values().flatten().map(|wav| wav.pcm.len()).sum();
            let entries = self.sfx.cache.len();
            if verb == "clearcache" {
                self.sfx.cache.clear();
                self.push_console_line(format!("Cleared {entries} sound entries ({bytes} PCM bytes)."));
            } else {
                self.push_console_line(format!("Sound cache: {entries} entries, {bytes} PCM bytes; {} map textures.",
                    self.active_map_textures.len()));
            }
            return Ok(());
        }
        let dirs = self.active_texture_dirs();
        let layers = self.active_data_layers.as_ref().ok_or("No active game.")?;
        let map = self.active_map.as_mut().ok_or("No active game.")?;
        let session = self.game_session.as_mut().ok_or("No active game.")?;
        match verb {
            "loadrmap" | "clearmgmframes" if arg.is_empty() => {
                let count = map.reload_navigation(layers, verb == "loadrmap");
                if count == 0 { return Err("Missing or invalid patrol graph.".into()); }
                self.push_console_line(format!("Loaded {count} waypoints."));
            }
            "recalcjumppads" => {
                map.refresh_navigation();
                self.push_console_line("Refreshed traversal links.");
            }
            "ai_botsdump" => {
                let rows: Vec<_> = map.bots.iter().enumerate().map(|(i, b)| {
                    let name = String::from_utf8_lossy(b.roster.option(b"n").unwrap_or(&b.roster.logic));
                    format!("Bot {} {name}: health={} weapon={} feet={:?} logic records={}",
                        i + 1, b.health, b.active_weapon, b.feet, b.logic.len())
                }).collect();
                self.push_console_line(format!("{} bots", rows.len()));
                for row in rows { self.push_console_line(row); }
            }
            "bot" | "bornbot" => {
                if map.bots.len() >= 32 { return Err("Bot limit reached.".into()); }
                let entry = crate::engine::bot_logic::BotRosterEntry::parse(arg.as_bytes())
                    .ok_or("Usage: bot <logic> [m=model] [t=1|2] [n=name]")?;
                if entry.option(b"m").is_some_and(|m| !m.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')) {
                    return Err("Invalid model name.".into());
                }
                let opts = TextureUploadOptions {
                    half_resolution: !self.advanced_graphics.texture_quality_high,
                    generate_mipmaps: true,
                    simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
                    compressed: self.advanced_graphics.compressed_textures,
                };
                let warnings = map.append_bots(layers, &[entry], is_team_game(&session.match_state.task_type), |name| {
                    if let Some((id, _, _)) = self.active_map_textures.iter()
                        .find(|(_, key, sky)| !sky && key.eq_ignore_ascii_case(name)) { return Some(*id); }
                    let tex = upload_rgba_texture_from_dirs(&dirs, name, true, opts)?;
                    self.active_map_textures.push((tex.id, name.to_vec(), false));
                    Some(tex.id)
                });
                if !warnings.is_empty() { return Err(warnings.join("; ")); }
                self.push_console_line("Bot spawned.");
            }
            "kick" | "removebot" => {
                if session.match_state.ctf.is_some() { return Err("Cannot renumber flag carriers during a flag match.".into()); }
                let name = arg.trim_matches('"');
                let index = map.bots.iter().position(|b|
                    b.roster.option(b"n").unwrap_or(&b.roster.logic).eq_ignore_ascii_case(name.as_bytes()))
                    .ok_or("No matching local bot.")?;
                let removed_id = map.bots[index].entity_id;
                map.remove_local_bot(index);
                let keep = |owner: &mut Option<usize>, owner_actor: &mut Option<crate::engine::sim::ActorId>| {
                    if *owner_actor == Some(crate::engine::sim::ActorId::Bot(removed_id)) {
                        return false;
                    }
                    if let Some(i) = owner {
                        if *i == index { return false; }
                        if *i > index { *i -= 1; }
                    }
                    true
                };
                session.match_state.projectiles.retain_mut(|p| keep(&mut p.owner_bot, &mut p.owner_actor));
                session.match_state.sonic_clouds.retain_mut(|c| keep(&mut c.owner, &mut c.owner_actor));
                self.push_console_line(format!("Removed {name}."));
            }
            _ => return Err("Usage: loadrmap (current map only)".into()),
        }
        Ok(())
    }
}
