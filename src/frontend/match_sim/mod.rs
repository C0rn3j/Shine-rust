//! Headless multi-player match simulation with zero `sdl3_window`, OpenGL, or audio dependencies.

pub mod combat;
pub mod net_session;
pub mod projectiles;
pub mod runner;
pub mod state;
pub mod step;
#[cfg(test)]
mod tests;
pub mod weapons;

pub use combat::begin_player_death;
pub use net_session::{ClientReplica, ServerHost};
pub use runner::{build_ctf_for_world, MatchConfig, MatchRunner};

#[cfg(test)]
pub(crate) fn test_data_dir() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("SHINE_TEST_DATA_DIRECTORY")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data"));
    dir.join("Maps").is_dir().then_some(dir)
}
pub use state::{
    deathmatch_result, is_dm_task_type, is_tdm_task_type, is_team_game, match_clock_seconds,
    match_reason_fallback, normalize_player_model_name, player_frag_delta, point_match_result,
    preview_standings, preview_team_scores, team_match_result, visible_standings, DeathCamera,
    MatchResult, MatchState, PlayerState,
};
pub use step::{step_match, step_match_frame, MatchStepConfig};
pub use weapons::{
    advance_elektra_release, advance_hyperblaster_release, advance_machinegun_release,
    best_available_weapon_on_empty, cycle_owned_weapon_with_ammo, grenade_reload_event_crossed,
    handed_right_sign, hyperblaster_fire_gate, is_weapon_busy, request_weapon_switch,
    shotgun_reload_event_crossed, single_shot_time, weapon_ammo_cost, weapon_ammo_slot,
    ElektraEvents, HyperblasterEvents, HyperblasterFireGate, MachinegunEvents, WeaponSwitchState,
};
