//! Thin local-client adapter forwarding fixed-tick gameplay steps to `crate::frontend::match_sim`.

mod presentation;
#[cfg(test)]
mod tests;

pub(super) use crate::frontend::match_sim::{
    begin_player_death, step_match, MatchStepConfig,
};

use super::*;

impl Sdl3Window {
    pub(super) fn update_player_movement(&mut self, dt: f32) {
        if self.active_map.is_none() {
            self.sfx.stop_door_loop();
            return;
        }
        if self.console_open {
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
        }
        let (tick_dt, ticks) = match self.game_session.as_mut() {
            Some(sess) if !sess.match_state.offline_paused => {
                (sess.match_state.clock.tick_dt(), sess.match_state.clock.advance_frame(dt))
            }
            _ => return,
        };
        let cfg_template = MatchStepConfig {
            force_respawn_delay: self.force_respawn_delay,
            auto_switch_weapon: self.game_options.auto_switch_weapon,
            sim_time_sec: 0.0,
        };
        let neutral_cmd = crate::engine::sim::PlayerCommand {
            aim_yaw_deg: self.cam_yaw,
            aim_pitch_deg: self.cam_pitch,
            ..Default::default()
        };
        let mut frame_events = Vec::new();
        let mut last_cmd = neutral_cmd;
        for _ in 0..ticks {
            let cmd = if self.console_open {
                neutral_cmd
            } else {
                self.sample_local_command(tick_dt)
            };
            last_cmd = cmd;
            if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) {
                let (_, sim_time_sec) = sess.match_state.clock.begin_tick();
                let cfg = MatchStepConfig { sim_time_sec, ..cfg_template };
                frame_events.extend(step_match(
                    map,
                    &mut sess.match_state,
                    &[(sess.local_player_id, cmd)],
                    tick_dt,
                    cfg,
                ));
            }
        }
        if let Some(map) = &mut self.active_map {
            map.flush_world_visual_events();
        }
        self.consume_gameplay_events(frame_events, dt, &last_cmd);
    }
}
