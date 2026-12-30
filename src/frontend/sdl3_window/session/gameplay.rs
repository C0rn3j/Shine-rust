//! Active match session combining authoritative `match_sim` state with
//! local client presentation state.

use crate::engine::sim::{EntityId, MatchWinner, PlayerId};
pub(in crate::frontend::sdl3_window) use crate::frontend::match_sim::state::{
    is_dm_task_type, is_tdm_task_type, is_team_game, match_reason_fallback,
    normalize_player_model_name, preview_standings, preview_team_scores, visible_standings,
    MatchResult, MatchState, PlayerState,
};
#[cfg(test)]
pub(in crate::frontend::sdl3_window) use crate::frontend::match_sim::state::{
    deathmatch_result, match_clock_seconds, player_frag_delta, point_match_result,
    team_match_result,
};

use super::*;

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn bot_shot_gain(source: [f32; 3], listener: [f32; 3]) -> f32 {
    let distance = source.iter().zip(listener).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
    if !distance.is_finite() { return 0.0; }
    (1.0 - (distance - 128.0).max(0.0) / 1920.0).clamp(0.0, 1.0)
}

pub(in crate::frontend::sdl3_window) const HUD_WEAPONS: [&str; 9] = [
    "Pistol",
    "MachineGun",
    "Shotgun",
    "Grenade Launcher",
    "Rifle",
    "Rocket Launcher",
    "HyperBlaster",
    "Elektra",
    "Sonic",
];

/// Local client-only presentation state (HUD timers, camera springs, audio cooldowns, decals).
pub(in crate::frontend::sdl3_window) struct LocalPresentationState {
    pub(in crate::frontend::sdl3_window) zoom: ViewZoom,
    pub(in crate::frontend::sdl3_window) announcement_remaining: f32,
    pub(in crate::frontend::sdl3_window) recoil_kick: f32,
    pub(in crate::frontend::sdl3_window) muzzle_flash_timer: f32,
    pub(in crate::frontend::sdl3_window) last_hud_shot: Option<(usize, f32)>,
    pub(in crate::frontend::sdl3_window) impacts: Vec<crate::frontend::map_view::ImpactEffect>,
    pub(in crate::frontend::sdl3_window) underwater_sound_timer: f32,
    pub(in crate::frontend::sdl3_window) step_sound_cooldown: f32,
    pub(in crate::frontend::sdl3_window) pain_sound_cooldown: f32,
    pub(in crate::frontend::sdl3_window) v_gun_offset: [f32; 3],
    pub(in crate::frontend::sdl3_window) view_weapon_spring: ViewWeaponSpring,
    pub(in crate::frontend::sdl3_window) target_player_hint: Option<(String, u8, f32)>,
    pub(in crate::frontend::sdl3_window) damage_view_kick: (f32, f32, f32),
    pub(in crate::frontend::sdl3_window) damage_indicator: Option<(f32, f32, f32)>,
    pub(in crate::frontend::sdl3_window) weapon_bar_highlight_timer: f32,
    pub(in crate::frontend::sdl3_window) pickup_hud: super::super::pickup_hud::PickupHud,
    pub(in crate::frontend::sdl3_window) third_person: bool,
    pub(in crate::frontend::sdl3_window) bob_xy_speed: f32,
    pub(in crate::frontend::sdl3_window) previous_view: super::super::view_motion::ViewAxes,
    pub(in crate::frontend::sdl3_window) view_origin_spring: ViewOriginSpring,
    pub(in crate::frontend::sdl3_window) view_origin_spring_offset: [f32; 3],
    pub(in crate::frontend::sdl3_window) last_eye_height: Option<f32>,
    pub(in crate::frontend::sdl3_window) eye_height_offset: f32,
}

impl Default for LocalPresentationState {
    fn default() -> Self {
        Self {
            zoom: ViewZoom::default(),
            announcement_remaining: 0.0,
            recoil_kick: 0.0,
            muzzle_flash_timer: 0.0,
            last_hud_shot: None,
            impacts: Vec::new(),
            underwater_sound_timer: 0.0,
            step_sound_cooldown: 0.0,
            pain_sound_cooldown: 0.0,
            v_gun_offset: [0.0; 3],
            view_weapon_spring: ViewWeaponSpring::default(),
            target_player_hint: None,
            damage_view_kick: (0.0, 0.0, 0.0),
            damage_indicator: None,
            weapon_bar_highlight_timer: 0.0,
            pickup_hud: Default::default(),
            third_person: false,
            bob_xy_speed: 0.0,
            previous_view: Default::default(),
            view_origin_spring: ViewOriginSpring::default(),
            view_origin_spring_offset: [0.0; 3],
            last_eye_height: None,
            eye_height_offset: 0.0,
        }
    }
}

impl LocalPresentationState {
    pub(in crate::frontend::sdl3_window) fn reset_for_respawn(&mut self) {
        self.zoom = ViewZoom::default();
        self.recoil_kick = 0.0;
        self.muzzle_flash_timer = 0.0;
        self.last_hud_shot = None;
        self.underwater_sound_timer = 0.0;
        self.step_sound_cooldown = 0.0;
        self.pain_sound_cooldown = 0.0;
        self.view_weapon_spring = ViewWeaponSpring::default();
        self.target_player_hint = None;
        self.damage_view_kick = (0.0, 0.0, 0.0);
        self.bob_xy_speed = 0.0;
        self.previous_view = Default::default();
        self.view_origin_spring.reset();
        self.view_origin_spring_offset = [0.0; 3];
        self.last_eye_height = None;
        self.eye_height_offset = 0.0;
    }
}

/// Client container uniting the authoritative match state, the local player's handle,
/// and local-only presentation state.
pub(in crate::frontend::sdl3_window) struct ActiveGameSession {
    pub(in crate::frontend::sdl3_window) match_state: MatchState,
    pub(in crate::frontend::sdl3_window) presentation: LocalPresentationState,
    pub(in crate::frontend::sdl3_window) local_player_id: PlayerId,
}

impl ActiveGameSession {
    pub(in crate::frontend::sdl3_window) fn new_local(
        mut match_state: MatchState,
        local_player: PlayerState,
        presentation: LocalPresentationState,
    ) -> Self {
        let local_player_id = match_state.players.insert(local_player);
        Self { match_state, presentation, local_player_id }
    }

    pub(in crate::frontend::sdl3_window) fn local_player(&self) -> &PlayerState {
        self.match_state
            .players
            .get(self.local_player_id)
            .expect("local player slot must stay live for active session")
    }

    pub(in crate::frontend::sdl3_window) fn local_player_mut(&mut self) -> &mut PlayerState {
        self.match_state
            .players
            .get_mut(self.local_player_id)
            .expect("local player slot must stay live for active session")
    }

    pub(in crate::frontend::sdl3_window) fn match_result(&self) -> Option<MatchResult> {
        self.match_state.match_result_for(Some(self.local_player_id))
    }

    pub(in crate::frontend::sdl3_window) fn match_end_reason(&self) -> Option<&'static str> {
        self.match_state.match_end_reason()
    }

    #[allow(dead_code)]
    pub(in crate::frontend::sdl3_window) fn set_local_match_result(
        &mut self,
        result: MatchResult,
        reason_key: &'static str,
    ) {
        let winner = match result {
            MatchResult::Win => MatchWinner::Player(self.local_player_id),
            MatchResult::Loss => MatchWinner::Bot(EntityId::INVALID),
            MatchResult::Draw => MatchWinner::Draw,
        };
        self.match_state.match_outcome = Some((winner, reason_key));
    }

    pub(in crate::frontend::sdl3_window) fn hud_clock(&self) -> u32 {
        self.match_state.hud_clock()
    }
}

pub(in crate::frontend::sdl3_window) fn weapon_fire_sound_candidates(weapon_idx: usize) -> &'static [&'static str] {
    match weapon_idx {
        0 => &["weapon/pistol/shot_2.wav"],
        1 => &["weapon/mg/mg_1.wav", "weapon/mg/mg_2.wav"],
        2 => &["weapon/shotgun/shot_1.wav"],
        3 => &["weapon/gl/shot.wav"],
        4 => &["weapon/rifle/shot.wav"],
        5 => &["weapon/rl/rl_6_1.wav", "weapon/rl/rl_4_1.wav", "weapon/rl/rl_1_1.wav"],
        6 => &["weapon/hyperblaster/shot.wav"],
        7 => &["weapon/elektra/elektra_fire_loop.wav"],
        _ => &["weapon/supersonic/shot.wav"],
    }
}

// Always stretch the rendered game frame to cover the entire OpenGL framebuffer
// (including fullscreen when the compositor/desktop resolution differs from the
// selected game resolution) instead of rendering a small box in a corner.
pub(in crate::frontend::sdl3_window) fn game_viewport(_game: (i32, i32), _window: (i32, i32), pixels: (i32, i32)) -> (i32, i32, i32, i32) {
    (0, 0, pixels.0.max(1), pixels.1.max(1))
}

// Convert SDL window-relative mouse coordinates into virtual game/UI coordinates
// matching the stretched framebuffer projection.
pub(in crate::frontend::sdl3_window) fn window_to_game_coords(x: f32, y: f32, window: (i32, i32), game: (i32, i32)) -> (f32, f32) {
    if window.0 > 0 && window.1 > 0 && game.0 > 0 && game.1 > 0 {
        (
            x * game.0 as f32 / window.0 as f32,
            y * game.1 as f32 / window.1 as f32,
        )
    } else {
        (x, y)
    }
}
