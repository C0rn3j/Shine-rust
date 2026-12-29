use super::*;

impl Sdl3Window {
    fn local_scores(&self) -> Vec<(String, i32, u32)> {
        let (Some(session), Some(map)) = (&self.game_session, &self.active_map) else {
            return Vec::new();
        };
        let mut rows = vec![(self.player_setup.name.clone(), session.local_player().frags, session.local_player().deaths)];
        rows.extend(map.bots.iter().map(|bot| {
            let name = bot.roster.option(b"n").unwrap_or(&bot.roster.logic);
            (String::from_utf8_lossy(name).into_owned(), bot.frags, bot.deaths)
        }));
        rows
    }

    pub(super) fn show_scores(&mut self, verb: &str, arg: &str) {
        let rows = self.local_scores();
        if rows.is_empty() {
            self.push_console_line("No active game.");
            return;
        }
        let target = if verb == "getscore" {
            let Some(index) = arg.parse::<usize>().ok().filter(|&i| i < rows.len()) else {
                self.push_console_line(format!("Usage: getscore <0-{}>", rows.len() - 1));
                return;
            };
            Some(index)
        } else { None };
        for (index, (name, frags, deaths)) in rows.into_iter().enumerate() {
            if target.is_some_and(|i| i != index) { continue; }
            if verb == "ping" {
                self.push_console_line(format!("{index} {name}: local (0 ms)"));
            } else {
                self.push_console_line(format!("{index} {name}: {frags} frags, {deaths} deaths, 0 ms"));
            }
        }
    }

    pub(super) fn local_chat(&mut self, verb: &str, text: &str) {
        if self.game_session.is_none() {
            self.push_console_line("No active game.");
            return;
        }
        if matches!(verb, "message" | "teammessage") {
            self.console_open = true;
            self.chat_prompt = Some(verb == "teammessage");
            self.console_input.clear();
            self.console_cursor = 0;
            self.console_ac_dismissed = true;
            self.keys_held.clear();
            self.input_accumulator.clear();
            self.mouse_left_held = false;
            self.set_relative_mouse(false);
            return;
        }
        let (channel, body) = if verb == "tell" {
            let args = crate::engine::runtime::tokenize_console_command(text.as_bytes());
            if args.len() < 2 {
                self.push_console_line("Usage: tell <name> <text>");
                return;
            }
            let name = String::from_utf8_lossy(&args[0]);
            let Some((recipient, _, _)) = self.local_scores().into_iter()
                .find(|(n, _, _)| n.eq_ignore_ascii_case(&name)) else {
                self.push_console_line(format!("No such player: {name}"));
                return;
            };
            (format!("[to {recipient}] "), String::from_utf8_lossy(&args[1..].join(&b' ')).into_owned())
        } else {
            let prefix = if verb == "say_team" { "[team] " } else { "" };
            (prefix.to_owned(), text.trim_matches('"').to_owned())
        };
        if body.is_empty() { return; }
        let line = format!("{channel}{}: {body}", self.player_setup.name).into_bytes();
        self.push_console_line(line.clone());
        self.hud_feed.push((line, self.scr_centertime));
        if self.hud_feed.len() > 4 { self.hud_feed.remove(0); }
    }
}
