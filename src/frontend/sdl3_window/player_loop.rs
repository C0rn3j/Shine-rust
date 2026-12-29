//! Thin local-client adapter forwarding gameplay ticks to `crate::frontend::match_sim`.

mod presentation;
#[cfg(test)]
mod tests;

pub(super) use crate::frontend::match_sim::{
    begin_player_death, step_match, MatchStepConfig,
};

use super::*;

impl Sdl3Window {
    pub(super) fn update_player_movement(&mut self, dt: f32) {
        if self.active_map.is_none() || self.console_open {
            self.sfx.stop_door_loop();
            if let Some(sess) = &mut self.game_session {
                let p = sess.local_player_mut();
                if p.weapon_fire_animation.is_some_and(|(weapon, _)| matches!(weapon, 1 | 6 | 7))
                {
                    p.weapon_fire_animation = None;
                }
                p.elektra_release_elapsed = None;
                p.machinegun_release_elapsed = None;
                p.hyperblaster_release_elapsed = None;
                p.hyperblaster_events = None;
            }
            return;
        }
        let cmd = self.sample_local_command(dt);
        let cfg = MatchStepConfig {
            force_respawn_delay: self.force_respawn_delay,
            auto_switch_weapon: self.game_options.auto_switch_weapon,
            sim_time_sec: self.start_time.elapsed().as_secs_f32(),
        };
        let events = if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session)
        {
            let ev = step_match(map, &mut sess.match_state, &[(sess.local_player_id, cmd)], dt, cfg);
            map.flush_world_visual_events();
            ev
        } else {
            return;
        };
        self.consume_gameplay_events(events, dt, &cmd);
    }
}
