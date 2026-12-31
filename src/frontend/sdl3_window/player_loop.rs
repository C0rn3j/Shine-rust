//! Thin local-client adapter forwarding fixed-tick gameplay steps to `crate::frontend::match_sim`.

mod presentation;
#[cfg(test)]
mod tests;

pub(super) use crate::frontend::match_sim::{
    begin_player_death, step_match_frame, MatchStepConfig,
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
        let cfg_template = MatchStepConfig {
            force_respawn_delay: self.force_respawn_delay,
            auto_switch_weapon: self.game_options.auto_switch_weapon,
            sim_time_sec: 0.0,
            falling_damage: self.cvar_bool("g_fallingdamage", true),
            friendly_fire: self.cvar_bool("g_friendlyfire", true),
        };
        let weapons_stay = self.cvar_bool("g_weaponsstay", false) || self.cvar_bool("sv_weaponstay", false);
        let allow_powerups = self.cvar_bool("g_allowpowerups", true);
        let team_game_pickups = self
            .game_session
            .as_ref()
            .is_some_and(|s| is_team_game(&s.match_state.task_type));
        if let Some(map) = self.active_map.as_mut() {
            map.weapons_stay = weapons_stay;
            map.allow_powerups = allow_powerups;
            map.team_game_pickups = team_game_pickups;
        }
        let neutral_cmd = crate::engine::sim::PlayerCommand {
            aim_yaw_deg: self.cam_yaw,
            aim_pitch_deg: self.cam_pitch,
            ..Default::default()
        };
        let mut last_cmd = neutral_cmd;
        let frame_events = {
            let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) else {
                return;
            };
            let local_id = sess.local_player_id;
            let zoom_enabled = sess.presentation.zoom.enabled;
            let tick_dt = sess.match_state.clock.tick_dt();
            let console_open = self.console_open;
            let keys_held = &self.keys_held;
            let controls_settings = &self.controls_settings;
            let game_options = &self.game_options;
            let cam_yaw = &mut self.cam_yaw;
            let cam_pitch = &mut self.cam_pitch;
            let mouse_left_held = self.mouse_left_held;
            let input_accumulator = &mut self.input_accumulator;
            let (_, events) = step_match_frame(
                &mut map.world,
                &mut sess.match_state,
                dt,
                |_, _| {
                    let cmd = if console_open {
                        neutral_cmd
                    } else {
                        Self::sample_local_command_from_state(
                            keys_held,
                            controls_settings,
                            game_options,
                            cam_yaw,
                            cam_pitch,
                            mouse_left_held,
                            zoom_enabled,
                            input_accumulator,
                            tick_dt,
                        )
                    };
                    last_cmd = cmd;
                    vec![(local_id, cmd)]
                },
                cfg_template,
            );
            map.flush_world_visual_events();
            events
        };
        self.consume_gameplay_events(frame_events, dt, &last_cmd);
    }
}
