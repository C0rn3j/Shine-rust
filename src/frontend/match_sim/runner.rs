//! Reusable headless match runner shared by dedicated servers, tests, and local clients.

use std::path::Path;

use crate::engine::bot_logic::BotRosterEntry;
use crate::engine::ctf::{CtfMatch, Team};
use crate::engine::custom_maps::DataLayers;
use crate::engine::sim::{
    EntityIdAllocator, GameplayEvent, MatchClock, PlayerCommand, PlayerId, SimRng,
    DEFAULT_GAMEPLAY_SEED, DEFAULT_TICK_HZ,
};
use crate::frontend::map_view::{load_headless_map_with_layers, MapWorld, WeaponRulesOverrides};

use super::state::{is_team_game, MatchState, PlayerState};
use super::step::{step_match, step_match_frame, MatchStepConfig};

/// Configuration for initializing and restarting a [`MatchRunner`].
#[derive(Clone, Debug)]
pub struct MatchConfig {
    pub map_name: String,
    pub task_type: String,
    pub score_limit: Option<i32>,
    pub time_limit_secs: Option<f32>,
    pub bot_skill: usize,
    pub bot_roster: Vec<BotRosterEntry>,
    pub weapon_rules: WeaponRulesOverrides,
    pub gameplay_seed: u32,
    pub tick_hz: u32,
    pub force_respawn_delay: f32,
    pub auto_switch_weapon: bool,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            map_name: "enter".to_string(),
            task_type: "Deathmatch".to_string(),
            score_limit: Some(20),
            time_limit_secs: None,
            bot_skill: 1,
            bot_roster: Vec::new(),
            weapon_rules: WeaponRulesOverrides::default(),
            gameplay_seed: DEFAULT_GAMEPLAY_SEED,
            tick_hz: DEFAULT_TICK_HZ,
            force_respawn_delay: 0.0,
            auto_switch_weapon: false,
        }
    }
}

/// Self-contained match host owning a [`MapWorld`], authoritative [`MatchState`],
/// and restartable [`MatchConfig`].
pub struct MatchRunner {
    pub world: MapWorld,
    pub match_state: MatchState,
    pub config: MatchConfig,
    data_layers: Option<DataLayers>,
}

fn build_ctf(world: &MapWorld, task_type: &str) -> Option<CtfMatch> {
    if task_type.eq_ignore_ascii_case("CTF") || task_type.eq_ignore_ascii_case("Assault") {
        let [blue, red] = world.ctf_bases?;
        Some(if task_type.eq_ignore_ascii_case("Assault") {
            CtfMatch::new_assault(blue, red)
        } else {
            CtfMatch::new(blue, red)
        })
    } else {
        None
    }
}

impl MatchRunner {
    /// Loads a map headlessly (no OpenGL, textures, or SDL3) and constructs a runner.
    pub fn load(
        config: MatchConfig,
        maps_dir: &Path,
        data_dir: Option<&Path>,
    ) -> Result<Self, String> {
        let path = crate::frontend::map_view::find_map_file_ci(maps_dir, &config.map_name)
            .ok_or_else(|| format!("map '{}' not found in {}", config.map_name, maps_dir.display()))?;
        let data_layers = data_dir.map(|d| DataLayers::single(d.to_path_buf()));
        let mut world = load_headless_map_with_layers(&path, data_layers.as_ref())?;
        world.apply_mode_pickup_rules(&config.weapon_rules);
        Ok(Self::from_world(world, config, data_layers))
    }

    /// Constructs a runner from an already-loaded [`MapWorld`].
    pub fn from_world(
        mut world: MapWorld,
        config: MatchConfig,
        data_layers: Option<DataLayers>,
    ) -> Self {
        let ctf = build_ctf(&world, &config.task_type);
        let mut match_state = MatchState::new(
            config.map_name.clone(),
            config.task_type.clone(),
            config.score_limit,
            config.time_limit_secs,
            None,
            None,
            ctf,
            config.bot_skill,
            config.weapon_rules.clone(),
        );
        match_state.clock = MatchClock::new(config.tick_hz);
        match_state.gameplay_rng = SimRng::new(config.gameplay_seed);
        Self::spawn_configured_bots(&mut world, data_layers.as_ref(), &config);
        Self { world, match_state, config, data_layers }
    }

    fn spawn_configured_bots(
        world: &mut MapWorld,
        data_layers: Option<&DataLayers>,
        config: &MatchConfig,
    ) {
        if config.bot_roster.is_empty() {
            return;
        }
        if let Some(layers) = data_layers {
            let team_game = is_team_game(&config.task_type);
            let _ = world.spawn_bots_og_rules_headless_with_layers(
                layers,
                &config.bot_roster,
                team_game,
                team_game,
            );
        }
    }

    /// Joins a human player at a free spawn point and returns its stable [`PlayerId`].
    pub fn join_player(
        &mut self,
        name: String,
        team: Option<Team>,
        model: Vec<u8>,
    ) -> PlayerId {
        let team_game = is_team_game(&self.config.task_type);
        let occupied: Vec<[f32; 3]> = self
            .match_state
            .players
            .iter()
            .filter(|(_, p)| p.health > 0)
            .map(|(_, p)| p.feet_pos)
            .collect();
        let (feet, yaw) = if occupied.is_empty() && self.match_state.players.is_empty() {
            (self.world.spawn_pos, self.world.spawn_yaw)
        } else {
            self.world.select_player_respawn_with_rng(
                team_game,
                team,
                &occupied,
                &mut self.match_state.gameplay_rng,
            )
        };
        let mut player = PlayerState::new_spawned(feet, model, team, None);
        player.name = name;
        player.aim_yaw_deg = yaw - 90.0;
        self.match_state.players.insert(player)
    }

    /// Removes a player from the match, invalidating its [`PlayerId`] generation.
    pub fn leave_player(&mut self, id: PlayerId) -> Option<PlayerState> {
        self.match_state.players.remove(id)
    }

    /// Executes exactly one fixed simulation tick.
    pub fn step_tick(&mut self, commands: &[(PlayerId, PlayerCommand)]) -> Vec<GameplayEvent> {
        let tick_dt = self.match_state.clock.tick_dt();
        let (_, sim_time_sec) = self.match_state.clock.begin_tick();
        let cfg = MatchStepConfig {
            force_respawn_delay: self.config.force_respawn_delay,
            auto_switch_weapon: self.config.auto_switch_weapon,
            sim_time_sec,
        };
        step_match(&mut self.world, &mut self.match_state, commands, tick_dt, cfg)
    }

    /// Advances the match through the shared fixed-tick [`step_match_frame`] driver.
    pub fn step_frame(
        &mut self,
        frame_dt: f32,
        commands_for_tick: impl FnMut(u64, f32) -> Vec<(PlayerId, PlayerCommand)>,
    ) -> (u32, Vec<GameplayEvent>) {
        let cfg = MatchStepConfig {
            force_respawn_delay: self.config.force_respawn_delay,
            auto_switch_weapon: self.config.auto_switch_weapon,
            sim_time_sec: 0.0,
        };
        step_match_frame(&mut self.world, &mut self.match_state, frame_dt, commands_for_tick, cfg)
    }

    /// Cleanly resets world state, scores, projectiles, sonic clouds, bots, RNG, and timers
    /// while keeping connected players' [`PlayerId`]s, names, teams, and models intact.
    pub fn restart(&mut self) {
        self.world.reset_for_restart();
        self.match_state.match_outcome = None;
        self.match_state.match_elapsed = 0.0;
        self.match_state.clock = MatchClock::new(self.config.tick_hz);
        self.match_state.offline_paused = false;
        self.match_state.projectiles.clear();
        self.match_state.sonic_clouds.clear();
        self.match_state.entity_ids = EntityIdAllocator::new();
        self.match_state.gameplay_rng = SimRng::new(self.config.gameplay_seed);
        self.match_state.team_score_audio = Default::default();
        self.match_state.deathmatch_score_audio = Default::default();
        self.match_state.ctf = build_ctf(&self.world, &self.config.task_type);
        Self::spawn_configured_bots(&mut self.world, self.data_layers.as_ref(), &self.config);

        let team_game = is_team_game(&self.config.task_type);
        let ids = self.match_state.players.ids();
        let mut occupied: Vec<[f32; 3]> = Vec::with_capacity(ids.len());
        for (idx, pid) in ids.into_iter().enumerate() {
            let team = self.match_state.players.get(pid).and_then(|p| p.team);
            let (feet, yaw) = if idx == 0 {
                (self.world.spawn_pos, self.world.spawn_yaw)
            } else {
                self.world.select_player_respawn_with_rng(
                    team_game,
                    team,
                    &occupied,
                    &mut self.match_state.gameplay_rng,
                )
            };
            occupied.push(feet);
            if let Some(p) = self.match_state.players.get_mut(pid) {
                p.frags = 0;
                p.deaths = 0;
                p.health = 100;
                p.armor = 0;
                p.feet_pos = feet;
                p.velocity = [0.0; 3];
                p.aim_yaw_deg = yaw - 90.0;
                p.aim_pitch_deg = 0.0;
                p.on_ground = false;
                p.knockback_time = 0.0;
                p.landing_time = 0.0;
                p.hurt_cooldown = 0.0;
                p.teleport_cooldown = 0.0;
                p.jumppad_cooldown = 0.0;
                p.last_cmd_seq = 0;
                p.reset_death_loadout(0.0);
                p.respawn_input_locked = false;
                p.weapon_switch = None;
            }
        }
    }
}
