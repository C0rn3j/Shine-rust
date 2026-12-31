//! `BotActor` state, damage/hit helpers, surface materials, and CTF flag visuals.

use crate::renderer::formats::effector::EffectorScriptIndex;
use super::*;

/// Per-bot item memory mirroring OG `ShineEng.dll` `C_ItemState`.
#[derive(Clone, Debug, Default)]
pub(in crate::frontend::map_view) struct BotItemState {
    /// `C_ItemState` float slot 3: simulation time when bot last visited/picked up the item.
    /// Zero-initialized at match start so `now - last_visited` starts at `now` and caps at `300.0s`.
    pub(in crate::frontend::map_view) last_visited: f32,
    /// `C_ItemState` byte slot `(4, 3)`: consecutive nav-stuck fail count (`-50.0` each).
    pub(in crate::frontend::map_view) fail_count: i8,
    /// `C_ItemState` ring buffer at `+0x70` (up to 8 failed/blocked positions).
    pub(in crate::frontend::map_view) bad_positions: Vec<[f32; 3]>,
    pub(in crate::frontend::map_view) bad_cursor: usize,
}

impl BotItemState {
    pub(in crate::frontend::map_view) fn record_bad_position(&mut self, pos: [f32; 3]) {
        if self.bad_positions.iter().any(|p| {
            let dx = p[0] - pos[0];
            let dy = p[1] - pos[1];
            let dz = p[2] - pos[2];
            dx.abs() <= 64.0 && dy.abs() <= 64.0 && dz.abs() <= 64.0 && dx * dx + dy * dy + dz * dz <= 4096.0
        }) {
            return;
        }
        if self.bad_positions.len() < 8 {
            self.bad_cursor = self.bad_positions.len();
            self.bad_positions.push(pos);
        } else {
            self.bad_cursor = (self.bad_cursor + 1) % 8;
            self.bad_positions[self.bad_cursor] = pos;
        }
    }

    pub(in crate::frontend::map_view) fn is_bad_position(&self, pos: [f32; 3]) -> bool {
        self.bad_positions.iter().any(|p| {
            let dx = p[0] - pos[0];
            let dy = p[1] - pos[1];
            let dz = p[2] - pos[2];
            dx * dx + dy * dy + dz * dz < 4096.0
        })
    }
}

pub(in crate::frontend::map_view) fn item_state_key(origin: [f32; 3]) -> [i32; 3] {
    [origin[0].round() as i32, origin[1].round() as i32, origin[2].round() as i32]
}

/// Per-enemy belief state mirroring OG `C_EnemyState` (`0x100a4ba0`/`0x100a50e0`/`0x100a5210`).
/// Unified enemy target identity for bot AI across human players and bots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BotTarget {
    Human(crate::engine::sim::PlayerId),
    Bot(usize),
}

impl BotTarget {
    #[inline]
    pub const fn bot_index(self) -> Option<usize> {
        match self {
            Self::Bot(idx) => Some(idx),
            Self::Human(_) => None,
        }
    }

    #[inline]
    pub const fn human_id(self) -> Option<crate::engine::sim::PlayerId> {
        match self {
            Self::Human(id) => Some(id),
            Self::Bot(_) => None,
        }
    }
}

/// Read-only snapshot of a connected human player passed into `LoadedMap::step_bots_multi`.
#[derive(Clone, Copy, Debug)]
pub struct HumanBotTarget {
    pub id: crate::engine::sim::PlayerId,
    pub feet: [f32; 3],
    pub health: f32,
    pub team: Option<crate::engine::ctf::Team>,
    pub active_weapon: usize,
    pub aimed_bot: Option<usize>,
    pub notarget: bool,
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct BotEnemyState {
    pub(in crate::frontend::map_view) last_seen_pos: [f32; 3],
    pub(in crate::frontend::map_view) last_visible_time: f32,
    pub(in crate::frontend::map_view) visible_now: bool,
    pub(in crate::frontend::map_view) estimated_hp: f32,
    pub(in crate::frontend::map_view) attacker_target: Option<BotTarget>,
    pub(in crate::frontend::map_view) attacker_expire_time: f32,
}

impl Default for BotEnemyState {
    fn default() -> Self {
        Self {
            last_seen_pos: [0.0; 3],
            last_visible_time: -100.0,
            visible_now: false,
            estimated_hp: 100.0,
            attacker_target: None,
            attacker_expire_time: 0.0,
        }
    }
}

/// Extra per-bot AI runtime state added to mirror remaining OG `ShineEng.dll` callbacks
/// (`OriginControl`, `Landing`, `SlimPolish`, `Say`, `Combat`, `C_EnemyState`, `CTF`/`DOM`).
#[derive(Clone, Debug, Default)]
pub(in crate::frontend::map_view) struct BotAiRuntimeState {
    /// `AICallback_OriginControl_Think` (`0x100baa90`) 0.3s anti-stuck watchdog.
    pub(in crate::frontend::map_view) origin_ctrl_timer: f32,
    pub(in crate::frontend::map_view) origin_ctrl_last_pos: [i32; 3],
    pub(in crate::frontend::map_view) origin_ctrl_stationary_ticks: u32,
    pub(in crate::frontend::map_view) origin_ctrl_stuck_ticks: u32,
    /// `AICallback_S_Landing` (`0x100c5b50`) / `Landing_Check` (`0x100bafe0`).
    pub(in crate::frontend::map_view) landing_active: bool,
    pub(in crate::frontend::map_view) landing_target: Option<[f32; 3]>,
    pub(in crate::frontend::map_view) landing_timeout: f32,
    /// `AICallback_SlimPolish_Think` (`0x100c0a20`) 0.5s timer.
    pub(in crate::frontend::map_view) slim_polish_timer: f32,
    /// `AICallback_Say_Init` (`0x100c3e10`) / `Say_event_entry` (`0x100c42a0`).
    pub(in crate::frontend::map_view) say_bank: crate::engine::bot_logic::BotSayBank,
    pub(in crate::frontend::map_view) say_last_time: f32,
    pub(in crate::frontend::map_view) say_burst_count: u32,
    /// Spawn/reset timestamp for `enemy_unseen_time` in `R_*_BaseGetItem`.
    pub(in crate::frontend::map_view) spawn_time: f32,
    /// `AICallback_S_TakeItem` (`0x100c46a0:83`) / `TakeItem_Check` (`0x100b7520:115`) 30.0s deadline.
    pub(in crate::frontend::map_view) take_item_timeout: f32,
    /// `OB_Fighting` -> `{Duel, Pros, Evas}` sub-objective state (`0x100b8f20`..`0x100be8f0`).
    pub(in crate::frontend::map_view) combat_submode: Option<crate::engine::bot_logic::CombatSubMode>,
    pub(in crate::frontend::map_view) combat_start_dist: f32,
    pub(in crate::frontend::map_view) combat_submode_timer: f32,
    pub(in crate::frontend::map_view) combat_evas_active: bool,
    pub(in crate::frontend::map_view) combat_strafe_flip_timer: f32,
    pub(in crate::frontend::map_view) combat_pros_staleness: f32,
    /// `C_EnemyState` belief memory keyed by enemy target.
    pub(in crate::frontend::map_view) enemy_states: std::collections::HashMap<BotTarget, BotEnemyState>,
    /// `CTF_Carrier_Check` (`0x10094650`) / `ASS_Carrier_Check` (`0x1009d3d0`) nav-stuck counter (`0..=20`).
    pub(in crate::frontend::map_view) carrier_stuck_count: i32,
    /// `C_EnemyState` timestamp for current pending `S_CheckAttack` turn target.
    pub(in crate::frontend::map_view) last_attacker_alert_pos: Option<[f32; 3]>,
    /// Per-bot cache mapping static point bit-keys (`[x,y,z].to_bits()`) to nearest refpoint index.
    pub(in crate::frontend::map_view) nearest_rp_cache: std::collections::HashMap<[u32; 3], usize>,
    pub(in crate::frontend::map_view) nearest_rp_cache_graph_len: usize,
    /// Independent `DOM_OB_FREE_WALKER_Think` (`0x100995b0`, 1.5s) /
    /// `DOM_OB_ATTACK_ENEMY_POINTS_Think` (`0x1009b150`, 1.0s) cadence timer.
    /// Initialized to `0.05s` on spawn/respawn (`DOM_OB_Main_Think` schedules first think at `now + 0.05`).
    pub(in crate::frontend::map_view) dom_think_initialized: bool,
    pub(in crate::frontend::map_view) dom_think_timer: f32,
    /// Tracks whether `pCurrent_waypoint` has been initialized after spawn/respawn.
    /// Under `--legacy-og-bugs`, simulates OG `RespawnClientEntity` (`0x10117a80`) leaving
    /// `pCurrent_waypoint == NULL` on the first `OB_FindItem` think (`RefreshBotVisibleWaypoints`
    /// `0x100e2610` leaves `nVisible_waypoint_count == 0`).
    pub(in crate::frontend::map_view) spawn_waypoint_initialized: bool,
    /// Launch edge position from OG `FindBotJumpPathToTarget` (`0x100e0500`, `CHANGE_BY_POINT_AND_JUMP`).
    pub(in crate::frontend::map_view) nav_jump_point: Option<[f32; 3]>,
    /// Drop-off edge coordinate for an active `CHANGE_BY_POINT_AND_FLY` nav path.
    pub(in crate::frontend::map_view) nav_fly_point: Option<[f32; 3]>,
    /// Seconds spent waiting motionless on a stopped lift (`ideal_bot_step_wip.cpp:301` 3.0s abort).
    pub(in crate::frontend::map_view) lift_wait_time: f32,
    /// 10 Hz timer for OG `UpdateBotAimAndMovementVectors` (`mfStayIfAheadHole`).
    pub(in crate::frontend::map_view) stay_ahead_hole_timer: f32,
    /// Tracks whether `CTF_OB_BaseDefender` has already been entered for the current role assignment
    /// (matches OG `Create objective CTF_OB_BaseDefender (0)` setting `pMain_objective = BaseDefender`).
    pub(in crate::frontend::map_view) ctf_base_defender_active: bool,
    /// Per-bot `EE_*` (`0x1009fcf0..0x100a4760`) ambient / Easter Egg state machine.
    pub(in crate::frontend::map_view) ee: crate::engine::ee_logic::BotEeState,
    /// Temporary `CSVPIdealBotObject::nHullRadius` override set by `EE_*` callbacks.
    pub(in crate::frontend::map_view) ee_hull_radius_override: Option<f32>,
    /// Temporary `CSVPIdealBotObject::nHullMinZ` offset (`[-32, 32]`) set by `EE_*` callbacks.
    pub(in crate::frontend::map_view) ee_hull_min_z_offset: f32,
    /// Temporary `FL_NO_KNOCKBACK` flag set by `EE_*` play callbacks.
    pub(in crate::frontend::map_view) ee_no_knockback: bool,
    /// True when `EE_*` `Skheta`/`BackSkheta` sets `ps->stats[2] = 13` (`ammo_cells`),
    /// hiding the third-person held weapon attachment.
    pub(in crate::frontend::map_view) ee_hide_held_weapon: bool,
    /// Under `--legacy-og-bugs`, emulates OG `CSVPIdealBotObject::OnThink` (`bot_object.cpp:135-156`)
    /// latching `BotCmd` every `0.10s` (10 Hz) plus `ClientInputConsumeButtonFraction` (`0.5f` on
    /// first press, `client_commands.cpp:323`).
    pub(in crate::frontend::map_view) cmd_think_timer: f32,
    pub(in crate::frontend::map_view) cmd_latched: bool,
    pub(in crate::frontend::map_view) latched_target: Option<[f32; 3]>,
    pub(in crate::frontend::map_view) latched_wish: [f32; 2],
    pub(in crate::frontend::map_view) latched_wish_speed: Option<f32>,
    pub(in crate::frontend::map_view) latched_jump: bool,
    pub(in crate::frontend::map_view) latched_pitch: f32,
    pub(in crate::frontend::map_view) prev_move_bits: u8,
    /// Under `--legacy-og-bugs`, emulates OG `CSVPIdealBotObject::OnSpawn` (`bot_object.cpp:132`) +
    /// `AICallback_Respawn_Check` (`ai_weapon_helpers.cpp:32`) keeping freshly spawned bots idle
    /// in `OB_Respawn` for `0.35s` before their first movement command integrates at `t=1.40s -> 1.50s`.
    pub(in crate::frontend::map_view) spawn_boot_timer: f32,
    pub(in crate::frontend::map_view) spawn_boot_initialized: bool,
}

/// Approximate native actor; the original instruction graph is not executed.
pub struct BotActor {
    pub entity_id: crate::engine::sim::EntityId,
    pub roster: crate::engine::bot_logic::BotRosterEntry,
    pub logic: Vec<crate::engine::bot_logic::LogicEntity>,
    pub ideal_profile: crate::engine::bot_logic::BotIdealProfile,
    pub feet: [f32; 3],
    pub yaw: f32,
    pub health: i32,
    pub armor: i32,
    pub owned_weapons: [bool; 9],
    pub ammo: [i32; 9],
    pub frags: i32,
    pub deaths: u32,
    pub respawn_timer: f32,
    pub velocity: [f32; 3],
    pub on_ground: bool,
    /// Cached `FL_PARTIALGROUND` (`0x400`) ledge-edge flag updated via `BotUpdatePartialGroundFlag` (`0x10067a80`).
    pub partial_ground: bool,
    pub knockback_time: f32,
    pub landing_time: f32,
    pub fire_cooldown: f32,
    pub(in crate::frontend::map_view) fire_burst_elapsed: f32,
    pub(in crate::frontend::map_view) fire_pause_remaining: f32,
    pub(in crate::frontend::map_view) fire_animation_remaining: f32,
    pub(in crate::frontend::map_view) aiming: bool,
    pub(in crate::frontend::map_view) aim_pitch: f32,
    pub(in crate::frontend::map_view) switch_animation_remaining: f32,
    pub(in crate::frontend::map_view) reload_sound_timer: Option<(usize, &'static str, f32)>,
    pub(in crate::frontend::map_view) hyperblaster_stop_timer: Option<f32>,
    pub active_weapon: usize,
    pub crouching: bool,
    pub(in crate::frontend::map_view) pain_animation_remaining: f32,
    pub(in crate::frontend::map_view) anim: PlayerAnimState,
    pub(in crate::frontend::map_view) death_variant: usize,
    pub(in crate::frontend::map_view) death_raw_health: i32,
    pub(in crate::frontend::map_view) pending_voice: Option<BotVoice>,
    pub(in crate::frontend::map_view) gibbed_now: bool,
    pub(in crate::frontend::map_view) gibbed: bool,
    pub(in crate::frontend::map_view) drop_weapon_pending: bool,
    pub(in crate::frontend::map_view) water_level: u8,
    pub(in crate::frontend::map_view) air_timer: f32,
    pub(in crate::frontend::map_view) drown_tick_timer: f32,
    pub(in crate::frontend::map_view) underwater_sound_timer: f32,
    pub(in crate::frontend::map_view) step_sound_cooldown: f32,
    pub(in crate::frontend::map_view) bob_cycle: f32,
    pub(in crate::frontend::map_view) pain_voice_cooldown: f32,
    pub(in crate::frontend::map_view) client_pain_sound_cooldown: f32,
    pub(in crate::frontend::map_view) patrol_index: usize,
    pub(in crate::frontend::map_view) stuck_time: f32,
    pub(in crate::frontend::map_view) patrol_target: Option<usize>,
    pub(in crate::frontend::map_view) patrol_previous: Option<usize>,
    pub(in crate::frontend::map_view) patrol_turn: usize,
    /// 3-slot ring buffer of recently visited Domination control point indices
    /// (`AICallback_DOM_ATTACK_ENEMY_POINTS_Think` `0x1009b150` slots 0..2, cursor slot 7).
    pub(in crate::frontend::map_view) dom_recent_points: [Option<usize>; 3],
    pub(in crate::frontend::map_view) dom_recent_cursor: usize,
    pub(in crate::frontend::map_view) dom_active_point: Option<usize>,
    /// Last DOM control point that failed with `NO_TRACE` (`DOM_OB_Main` slot 6) plus
    /// bot position at failure so disconnected islands do not retry at 30 Hz from the same spot.
    pub(in crate::frontend::map_view) dom_last_failed_point: Option<(usize, [f32; 3])>,
    pub(in crate::frontend::map_view) dom_stuck_count: u8,
    /// Last-known visible enemy eye position and seconds elapsed since LOS was lost
    /// (`AICallback_RLAUNCHER_Fire_Check_1` `0x100b30a0`: 0.6s; `HYPERBLASTER` `0x100b0e60`: 0.3s).
    pub(in crate::frontend::map_view) last_enemy_pos: Option<[f32; 3]>,
    pub(in crate::frontend::map_view) last_enemy_lost_time: f32,
    /// OG `CTF_OB_BaseDefender` state (`0x10094ef0` / `0x10095130`): when `true`, the
    /// defender is returning to own flag stand; once inside 250u it releases to `OB_FindItem`
    /// and re-checks every 2.0s whether distance exceeds 450u.
    pub(in crate::frontend::map_view) ctf_defend_returning: bool,
    pub(in crate::frontend::map_view) ctf_defend_timer: f32,
    /// Cached refpoint origin for `CTF_OB_CarrierDefender` (`0x100954e0` / `0x10095670`),
    /// refreshed on a 1.0s cadence instead of chasing the carrier's live position every frame.
    pub(in crate::frontend::map_view) ctf_carrier_defend_target: Option<[f32; 3]>,
    /// Per-bot `C_ItemState` memory keyed by quantized item origin.
    pub(in crate::frontend::map_view) item_states: std::collections::HashMap<[i32; 3], BotItemState>,
    /// Per-bot `RefreshBotVisibleWaypoints` (`0x100e2610`) 256-node / 32-hop BFS cache.
    pub(in crate::frontend::map_view) visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache,
    /// Last pickup target currently being pursued (for `C_ItemState` stuck recording).
    pub(in crate::frontend::map_view) active_pickup_target: Option<[f32; 3]>,
    /// OG `AICallback_FindItem_Think` (`0x100b7c90`) think cooldown (`4.0s` between re-evals,
    /// `0.0s` immediately on pickup/nav-stuck per `AICallback_FindItem_event_entry` `0x100b86b0`).
    pub(in crate::frontend::map_view) find_item_think_timer: f32,
    /// Stored navigation waypoint path mirroring OG `ReconstructWaypointPathDescriptors`
    /// (`0x10108610`): `pPathResult+0x28` (up to 64 entries), cursor `+0x528`, target.
    pub(in crate::frontend::map_view) active_nav_path: Vec<[f32; 3]>,
    pub(in crate::frontend::map_view) nav_path_cursor: usize,
    pub(in crate::frontend::map_view) nav_path_target: Option<[f32; 3]>,
    /// OG `AICallback_Walk_GetTargetsFild` (`0x100bb610`) recent cluster history (max `min(n/3, 8)`).
    pub(in crate::frontend::map_view) walk_recent_clusters: Vec<usize>,
    /// OG `AICallback_S_Walk` (`0x100c5be0`) `15.0s` objective timeout.
    pub(in crate::frontend::map_view) walk_timeout: f32,
    /// OG `AICallback_R_Fighting` (`0x100c26d0`) committed enemy target and time since switch.
    pub(in crate::frontend::map_view) combat_target: Option<BotTarget>,
    pub(in crate::frontend::map_view) combat_target_elapsed: f32,
    /// OG `AICallback_FightingPros_GetTargetsFild` (`0x100bd5e0`) cached tactical waypoint and
    /// remaining hold time so 30 Hz stepping does not oscillate across a Voronoi midpoint
    /// (`konst`) or a `24u` arrival ring (`leonova`). `Some((None, rem))` marks arrival while
    /// advancing toward the enemy for the remainder of the hold.
    pub(in crate::frontend::map_view) fighting_pros_target: Option<(Option<[f32; 3]>, f32)>,
    pub(in crate::frontend::map_view) ai: BotAiRuntimeState,
    pub(in crate::frontend::map_view) strafe_side: bool,
    pub(in crate::frontend::map_view) deviation: super::super::deviation::DeviationState,
    pub(in crate::frontend::map_view) teleport_cooldown: f32,
    pub(in crate::frontend::map_view) jumppad_cooldown: f32,
    pub(in crate::frontend::map_view) hurt_cooldown: f32,
    pub(in crate::frontend::map_view) respawn_button_state: u8,
    pub(in crate::frontend::map_view) hit_location_damage: [i16; 4],
    pub(in crate::frontend::map_view) hit_location_bleed: [i8; 4],
    pub(in crate::frontend::map_view) bleed_drop_timer: f32,
    pub(in crate::frontend::map_view) bleed_accum: f32,
    /// Per-alias-group accumulated damage (`CEntity + 0x208`, clamped to `[0.0, 100.0]`).
    pub(in crate::frontend::map_view) body_group_damage: [f32; 8],
    /// Per-alias-group blood/damage level (`CEntity + 0x334` `aMod_group_efs[8]`: `0`, `1`, or `2`).
    pub(in crate::frontend::map_view) body_group_levels: [u8; 8],
    pub boomer_timer: f32,
    pub protector_timer: f32,
    pub protector_regen_timer: f32,
    pub fatality_timer: f32,
    pub medipacks: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceMarkKind {
    Bullet,
    Burn,
    Blood,
    Oil,
    BloodFlow,
    OilFlow,
    HyperBlaster,
}

impl BotActor {
    pub fn is_robotic(&self) -> bool {
        let model = self.roster.option(b"m").unwrap_or(&self.roster.logic);
        is_robotic_player_model(model)
    }
}

pub fn is_robotic_player_model(model: &[u8]) -> bool {
    model.windows(5).any(|w| w.eq_ignore_ascii_case(b"lr300"))
}

#[derive(Default)]
pub struct BotStepResult {
    pub player_damage: Vec<(usize, i32)>,
    pub player_damage_hits: Vec<[f32; 3]>,
    pub human_damage: Vec<(usize, crate::engine::sim::PlayerId, i32, [f32; 3])>,
    pub shots: Vec<([f32; 3], usize)>,
    pub shot_yaws: Vec<f32>,
    pub spawns: Vec<[f32; 3]>,
    pub projectiles: Vec<Projectile>,
    pub surface_sounds: Vec<(&'static str, [f32; 3])>,
    pub bot_kills: Vec<(usize, usize, usize)>,
    pub bot_env_deaths: Vec<usize>,
    pub bot_chat: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotVoice { Pain(i32), Death, Drown, Gurp }

impl BotActor {
    /// Whether this bot can perform a rocket jump (`CheckBotCanRocketJump` `0x100e1a30`).
    pub fn can_rocket_jump(&self, skill: u8, rules: &WeaponRulesOverrides) -> bool {
        if rules.tactical_mode || skill < 5 {
            return false;
        }
        if !self.owned_weapons[5] || self.ammo[5] < 1 {
            return false;
        }
        if !self.on_ground || self.crouching || self.health < 40 {
            return false;
        }
        let self_factor = rules.tct_self_radius_damage_factor;
        if self_factor > 0.7 {
            return false;
        }
        let effective_hp = if self.armor > 0 {
            self.health as f32 * 3.333
        } else {
            self.health as f32
        };
        effective_hp - 15.0 >= rules.damages[5] as f32 * self_factor
    }

    /// Applies damage matching `ApplyEntityDamageAndKnockback` (`0x101131e0`),
    /// `PlayerDie` (`0x10116d40`, `flGib_health = -50.0` from `RespawnClientEntity` `0x10117a80`),
    /// and `CommitPlayerEntityRespawnState` (`PlayerExplode` `0x10116cb0`) for `cDeadflag == 1` corpses.
    pub(in crate::frontend::map_view) fn apply_raw_health_damage(&mut self, take: i32) {
        let previous = self.health;
        if previous <= 0 {
            if !self.gibbed && take > 0 {
                self.gibbed_now = true;
                self.gibbed = true;
            }
            return;
        }
        let raw_health = self.health - take;
        self.health = raw_health.max(0);
        if raw_health <= -50 {
            self.gibbed_now = true;
            self.gibbed = true;
        }
        if self.health == 0 {
            self.death_raw_health = raw_health;
            self.death_variant = (raw_health.unsigned_abs() as usize + self.deaths as usize) % 6;
            if self.active_weapon > 0 && self.active_weapon < 9 && self.ammo[self.active_weapon] > 0 {
                self.drop_weapon_pending = true;
            }
        } else if self.health < previous {
            self.pain_animation_remaining = 0.25;
        }
        self.queue_damage_voice(previous);
    }

    pub(in crate::frontend::map_view) fn apply_combat_damage(&mut self, damage: i32) {
        let absorbed = self.armor.min(damage / 2);
        self.armor -= absorbed;
        let take = (damage - absorbed).max(0);
        self.add_body_damage(take as f32, None);
        self.apply_raw_health_damage(take);
    }

    /// Mirrors `OGLSmdModel::AddAllSmdBoneGroupValues` (`0x2001c470`) and
    /// `OGLSmdModel::AddSmdBoneGroupValue` (`0x2001c3b0`):
    /// accumulates damage per alias group in `[0.0, 100.0]` and maps
    /// `< 30.0 -> 0`, `30.0..50.0 -> 1`, `>= 50.0 -> 2`.
    /// Passing `group = None` updates all alias groups (OG `hitgroup == -2`).
    pub(in crate::frontend::map_view) fn add_body_damage(&mut self, delta: f32, group: Option<usize>) {
        apply_body_group_damage(&mut self.body_group_damage, &mut self.body_group_levels, delta, group);
    }

    /// Mirrors `RespawnClientEntity` (`0x10117a80`) clearing `CEntity + 0x208..` and `aMod_group_efs`.
    pub(in crate::frontend::map_view) fn reset_body_damage(&mut self) {
        self.body_group_damage = [0.0; 8];
        self.body_group_levels = [0; 8];
    }
}

/// Mirrors `OGLSmdModel::AddAllSmdBoneGroupValues` (`0x2001c470`) and
/// `OGLSmdModel::AddSmdBoneGroupValue` (`0x2001c3b0`):
/// accumulates damage per alias group in `[0.0, 100.0]` and maps
/// `< 30.0 -> 0`, `30.0..50.0 -> 1`, `>= 50.0 -> 2`.
/// Passing `group = None` updates all alias groups (OG `hitgroup == -2`).
pub fn apply_body_group_damage(
    damage_accum: &mut [f32; 8],
    levels: &mut [u8; 8],
    delta: f32,
    group: Option<usize>,
) {
    if delta <= 0.0 || !delta.is_finite() {
        return;
    }
    let apply = |dmg: &mut f32, lvl: &mut u8| {
        *dmg = (*dmg + delta).clamp(0.0, 100.0);
        *lvl = if *dmg >= 50.0 {
            2
        } else if *dmg >= 30.0 {
            1
        } else {
            0
        };
    };
    match group {
        Some(i) if i < damage_accum.len() => apply(&mut damage_accum[i], &mut levels[i]),
        _ => {
            for i in 0..damage_accum.len() {
                apply(&mut damage_accum[i], &mut levels[i]);
            }
        }
    }
}

impl BotActor {

    pub(in crate::frontend::map_view) fn queue_damage_voice(&mut self, previous_health: i32) {
        if previous_health <= 0 || self.health >= previous_health { return; }
        if self.health <= 0 { self.pending_voice = Some(BotVoice::Death); }
        else if self.pain_voice_cooldown <= 0.0 && self.client_pain_sound_cooldown <= 0.0 {
            self.pending_voice = Some(BotVoice::Pain(self.health));
            self.pain_voice_cooldown = 0.7;
            self.client_pain_sound_cooldown = 0.5;
        } else if matches!(self.pending_voice, Some(BotVoice::Pain(_))) {
            self.pending_voice = Some(BotVoice::Pain(self.health));
        }
    }

    pub(in crate::frontend::map_view) fn queue_ee_impulse_pain_voice(&mut self, fast_pain_sound: bool) {
        if self.health <= 0 { return; }
        if self.pain_voice_cooldown <= 0.0 && self.client_pain_sound_cooldown <= 0.0 {
            self.pending_voice = Some(BotVoice::Pain(self.health.max(100)));
            self.pain_voice_cooldown = 0.7;
            self.client_pain_sound_cooldown = if fast_pain_sound { 0.3 } else { 0.5 };
        }
    }

    pub fn take_voice(&mut self) -> Option<BotVoice> {
        self.pending_voice.take()
    }

    pub fn take_gibbed(&mut self) -> bool {
        std::mem::take(&mut self.gibbed_now)
    }

    /// Select the highest-scoring owned weapon with ammo for the engagement distance,
    /// mirroring `EvaluateBotFightingWeaponScores` (`0x100b9760`), falling back to Pistol (0).
    pub fn select_combat_weapon(&self, distance: f32) -> usize {
        self.select_combat_weapon_with_elevation(distance, 0.0)
    }

    /// 3-profile weapon scoring mirroring `EvaluateBotFightingWeaponScores` (`0x100b9760`)
    /// and `SelectBotFightingWeapon` (`0x100bbd70`). Fixes the OG Elektra typo (`7` instead of `6`).
    pub fn select_combat_weapon_with_elevation(&self, distance: f32, dz: f32) -> usize {
        self.select_combat_weapon_with_rules(distance, dz, 100)
    }

    /// 3-profile weapon scoring with configurable `w_sonic_shot_size`.
    pub fn select_combat_weapon_with_rules(
        &self,
        distance: f32,
        dz: f32,
        sonic_shot_size: i32,
    ) -> usize {
        let d = distance.max(0.0);
        let z_ratio = if d > 1e-4 { dz / d } else { 0.0 };
        let hp = self.health as f32;

        let mut base_long = 0.0f32;
        let mut base_close = 0.0f32;
        let mut base_low = 0.0f32;
        if d < 512.0 {
            if hp <= 50.0 {
                base_low = 20.0;
            } else {
                base_close = ((hp - 50.0) * 10.0 + 70.0) as i32 as f32;
            }
        } else if d < 1024.0 {
            base_long = 10.0;
            if hp < 20.0 {
                base_low = 30.0;
            }
        } else if hp >= 20.0 {
            base_long = 20.0;
        } else {
            base_low = 40.0;
        }
        if z_ratio > 0.0 { base_long += 10.0; }
        if z_ratio > 0.5 { base_long += 10.0; }
        if z_ratio > 0.7 { base_long += 10.0; }

        let (mut wep1, mut s1) = (0usize, -300.0f32);
        let (mut wep2, mut s2) = (0usize, -500.0f32);
        let (mut wep3, mut s3) = (0usize, -200.0f32);

        let mut consider = |w: usize, l: f32, c: f32, lo: f32| {
            let sl = base_long + l;
            let sc = base_close + c;
            let slo = base_low + lo;
            if sl > s1 { s1 = sl; wep1 = w; }
            if sc > s2 { s2 = sc; wep2 = w; }
            if slo > s3 { s3 = slo; wep3 = w; }
        };

        // Rifle (4)
        if self.owned_weapons[4] && self.ammo[4] > 0 {
            let ammo = self.ammo[4];
            let (mut l, mut c, mut lo) = if ammo > 5 { (30.0, 20.0, 20.0) } else { (20.0, 15.0, 10.0) };
            if d > 512.0 { l += 10.0; c += 5.0; lo += 10.0; }
            if d > 1024.0 { l += 20.0; }
            if d > 2048.0 { l += 40.0; }
            consider(4, l, c, lo);
        }
        // Shotgun (2)
        if self.owned_weapons[2] && self.ammo[2] > 0 {
            let ammo = self.ammo[2];
            let mut c = if d < 1024.0 { 20.0 } else { 10.0 };
            if ammo > 10 { c += 10.0; }
            let (mut l, mut lo) = (5.0, 2.0);
            if d < 512.0 { c += 30.0; lo = 22.0; l = 20.0; }
            if d < 200.0 { c += 30.0; }
            consider(2, l, c, lo);
        }
        // Supersonic (8, shares ammo[6])
        let sonic_sz = sonic_shot_size.max(1) as f32;
        let sonic_cells = self.ammo[6] as f32;
        if self.owned_weapons[8] && sonic_cells > sonic_sz {
            let mut l = if sonic_cells > sonic_sz * 2.0 { 30.0 } else { 20.0 };
            if d < 512.0 { l -= 30.0; }
            if d > 512.0 { l += 30.0; }
            if d > 1024.0 { l += 30.0; }
            if d > 2048.0 { l += 30.0; }
            let mut lo = if sonic_cells > sonic_sz * 2.0 { 35.0 } else { 25.0 };
            if sonic_cells > sonic_sz * 3.0 { lo += 10.0; }
            if d < 256.0 { lo -= 20.0; }
            if d > 256.0 { lo += 30.0; }
            if d > 512.0 { lo += 30.0; }
            if d > 1024.0 { lo += 30.0; }
            consider(8, l, f32::NEG_INFINITY, lo);
        }
        // Rocket Launcher (5)
        if self.owned_weapons[5] && self.ammo[5] > 0 {
            let ammo = self.ammo[5];
            let mut z = 0.0f32;
            if z_ratio > 0.0 { z += 10.0; }
            if z_ratio > 0.5 { z += 10.0; }
            if z_ratio > 0.7 { z += 10.0; }
            let mut lo = z + 15.0;
            let mut c = z + 20.0;
            let mut l = lo;
            if ammo > 5 { l += 15.0; lo += 5.0; c = 10.0; }
            if d < 150.0 {
                l -= 30.0;
                c -= 30.0;
            } else if d < 512.0 {
                l += 30.0;
                c += 30.0;
                lo += 50.0;
            } else if d < 1024.0 {
                l += 10.0;
                lo += 20.0;
            } else {
                l -= 20.0;
            }
            consider(5, l, c, lo);
        }
        // Grenade Launcher (3)
        if self.owned_weapons[3] && self.ammo[3] > 0 {
            let ammo = self.ammo[3];
            let mut z = 0.0f32;
            if z_ratio < 0.0 {
                z = if d > 200.0 { -60.0 } else { -10.0 };
            }
            if z_ratio > 0.0 { z += 30.0; }
            if z_ratio > 0.5 { z += 30.0; }
            if z_ratio > 0.7 { z += 30.0; }
            let mut l = z + 15.0;
            let mut lo = z + 35.0;
            if ammo > 5 { l += 5.0; lo += 15.0; }
            if d < 256.0 {
                l += 10.0; lo += 15.0;
            } else if d < 512.0 {
                lo += 15.0;
            } else if d >= 1024.0 {
                l -= 20.0; lo -= 15.0;
            } else {
                l -= 10.0;
            }
            consider(3, l, z, lo);
        }
        // Machinegun (1)
        if self.owned_weapons[1] && self.ammo[1] > 0 {
            let ammo = self.ammo[1];
            let (mut l, mut c) = if ammo > 15 { (20.0, 50.0) } else { (15.0, 40.0) };
            if ammo > 50 { l += 15.0; c += 20.0; }
            if d < 256.0 { l += 20.0; c += 20.0; }
            else if d < 512.0 { l += 10.0; c += 10.0; }
            consider(1, l, c, 5.0);
        }
        // Hyperblaster (6)
        if self.owned_weapons[6] && self.ammo[6] > 0 {
            let ammo = self.ammo[6];
            let (mut l, mut c, mut lo) = if ammo > 15 { (30.0, 20.0, 10.0) } else { (15.0, 10.0, 5.0) };
            if ammo > 50 { l += 10.0; c += 5.0; lo += 25.0; }
            if ammo > 100 { l += 10.0; c += 5.0; }
            if d < 256.0 { l += 20.0; c += 20.0; lo += 15.0; }
            else if d < 512.0 { l += 10.0; c += 10.0; lo += 25.0; }
            consider(6, l, c, lo);
        }
        // Elektra (7): fixed OG bug where winner ID was written as 6 instead of 7.
        if self.owned_weapons[7] && self.ammo[7] > 0 {
            let ammo = self.ammo[7];
            let (mut l, mut c, mut lo) = if ammo > 15 { (30.0, 15.0, 10.0) } else { (15.0, 0.0, 5.0) };
            if ammo > 50 { l += 10.0; c += 45.0; lo += 25.0; }
            if ammo > 100 { l += 10.0; c += 25.0; }
            consider(7, l + d.min(2000.0) * 0.04, c, lo);
        }

        let (mut best_w, mut win_s) = (wep2, base_close);
        if win_s < base_long { best_w = wep1; win_s = base_long; }
        if win_s < base_low { best_w = wep3; }
        best_w
    }

    pub(in crate::frontend::map_view) fn take_pickup(&mut self, kind: PickupKind) {
        match kind {
            PickupKind::Health { amount, overheal } => {
                self.health = (self.health + amount).min(if overheal { 200 } else { 100 });
                self.hit_location_bleed = [0; 4];
                self.bleed_drop_timer = 0.0;
                self.bleed_accum = 0.0;
            }
            PickupKind::Armor { amount, max_armor } =>
                self.armor = (self.armor + amount).min(max_armor),
            PickupKind::Weapon { weapon_idx, ammo_amount } if weapon_idx < 9 => {
                self.owned_weapons[weapon_idx] = true;
                let slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                let cap = PickupKind::max_ammo_for_weapon(weapon_idx);
                self.ammo[slot] = self.ammo[slot].saturating_add(ammo_amount).min(cap);
            }
            PickupKind::Ammo { weapon_idx, amount } if weapon_idx < 9 => {
                let slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                let cap = PickupKind::max_ammo_for_weapon(weapon_idx);
                self.ammo[slot] = self.ammo[slot].saturating_add(amount).min(cap);
            }
            PickupKind::Powerup(PowerupKind::Boomer) => self.boomer_timer = 20.0,
            PickupKind::Powerup(PowerupKind::Protector) => {
                self.protector_timer = 20.0;
                self.protector_regen_timer = 0.0;
            }
            PickupKind::Powerup(PowerupKind::Fatality) => self.fatality_timer = 20.0,
            PickupKind::Medipack => self.medipacks += 1,
            _ => {}
        }
    }
}

/// Intersect a normalized ray with a standing player's world-space bounds.
pub fn player_ray_distance(start: [f32; 3], dir: [f32; 3], feet: [f32; 3], max: f32) -> Option<f32> {
    let min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2]];
    let max_bounds = [feet[0] + PLAYER_RADIUS, feet[1] + PLAYER_RADIUS, feet[2] + PLAYER_HEIGHT];
    let (mut near, mut far) = (0.0f32, max);
    for axis in 0..3 {
        if dir[axis].abs() < 1e-6 {
            if start[axis] < min[axis] || start[axis] > max_bounds[axis] { return None; }
        } else {
            let a = (min[axis] - start[axis]) / dir[axis];
            let b = (max_bounds[axis] - start[axis]) / dir[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
            if near > far { return None; }
        }
    }
    Some(near)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SurfaceMaterial {
    #[default]
    Beton,
    Metal,
    Wood,
    Sand,
    Mud,
}

impl SurfaceMaterial {
    pub fn from_material_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "metal" => Self::Metal,
            "wood" => Self::Wood,
            "sand" => Self::Sand,
            "mud" => Self::Mud,
            _ => Self::Beton,
        }
    }

    pub fn footstep_sounds(self) -> &'static [&'static str; 2] {
        match self {
            Self::Beton => &["player/beton_run_1_l.wav", "player/beton_run_1_r.wav"],
            Self::Metal => &["player/metal_run_1_l.wav", "player/metal_run_1_r.wav"],
            Self::Wood => &["player/wood_run_1_l.wav", "player/wood_run_1_r.wav"],
            Self::Sand => &["player/sand_run_1_l.wav", "player/sand_run_1_r.wav"],
            Self::Mud => &["player/mud_run_1_l.wav", "player/mud_run_1_r.wav"],
        }
    }

    pub fn jump_sound(self) -> &'static str {
        match self {
            Self::Beton => "player/beton_jump.wav",
            Self::Metal => "player/metal_jump.wav",
            Self::Wood => "player/wood_jump.wav",
            Self::Sand => "player/sand_jump.wav",
            Self::Mud => "player/mud_jump.wav",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceMaterialSounds {
    pub footsteps: [String; 2],
    pub jump: String,
}

impl From<SurfaceMaterial> for SurfaceMaterialSounds {
    fn from(mat: SurfaceMaterial) -> Self {
        let steps = mat.footstep_sounds();
        Self {
            footsteps: [steps[0].to_string(), steps[1].to_string()],
            jump: mat.jump_sound().to_string(),
        }
    }
}

/// Parse `DeclareMaterial '<Name>' ( FootSound = ... RFootSound = ... HitSound = ... )`
/// entries from `.Effector 'Materials'` (including custom-map overrides like `Snow`,
/// `Dirty`, or `Pol`).
pub(in crate::frontend::map_view) fn parse_declared_material_sounds(
    scripts: &EffectorScriptIndex,
) -> std::collections::HashMap<String, SurfaceMaterialSounds> {
    let mut out = std::collections::HashMap::new();
    let Some(tokens) = scripts.get("Materials") else {
        return out;
    };
    let mut i = 0usize;
    while i < tokens.len() {
        if tokens[i].eq_ignore_ascii_case("declarematerial")
            && let Some(mat_name) = tokens.get(i + 1)
            && tokens.get(i + 2).map(String::as_str) == Some("(")
        {
            let body_start = i + 3;
            let mut depth = 1usize;
            let mut j = body_start;
            while j < tokens.len() && depth > 0 {
                match tokens[j].as_str() {
                    "(" => depth += 1,
                    ")" => depth -= 1,
                    _ => {}
                }
                j += 1;
            }
            if depth != 0 {
                break;
            }
            let body = &tokens[body_start..j - 1];
            let mut foot_l: Option<String> = None;
            let mut foot_r: Option<String> = None;
            let mut hit: Option<String> = None;
            for w in body.windows(3) {
                if w[1] != "=" {
                    continue;
                }
                let val = w[2].replace('\\', "/");
                if w[0].eq_ignore_ascii_case("footsound") {
                    foot_l = Some(val);
                } else if w[0].eq_ignore_ascii_case("rfootsound") {
                    foot_r = Some(val);
                } else if w[0].eq_ignore_ascii_case("hitsound") {
                    hit = Some(val);
                }
            }
            let default_sounds = SurfaceMaterialSounds::from(SurfaceMaterial::from_material_name(mat_name));
            let l = foot_l.unwrap_or_else(|| default_sounds.footsteps[0].clone());
            let r = foot_r.unwrap_or_else(|| l.clone());
            let jump = hit.unwrap_or(default_sounds.jump);
            out.insert(
                mat_name.to_ascii_lowercase(),
                SurfaceMaterialSounds {
                    footsteps: [l, r],
                    jump,
                },
            );
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

pub(in crate::frontend::map_view) fn effector_surface_material_name(name: &str, scripts: &EffectorScriptIndex) -> Option<String> {
    let tokens = scripts
        .get(name)
        .or_else(|| scripts.get(&format!("{name}_bump")))?;
    crate::renderer::formats::effector::parse_ui_effector_body(tokens)
        .ok()
        .and_then(|eff| eff.material)
}

pub(in crate::frontend::map_view) fn effector_surface_material(name: &str, scripts: &EffectorScriptIndex) -> SurfaceMaterial {
    effector_surface_material_name(name, scripts)
        .map(|mat| SurfaceMaterial::from_material_name(&mat))
        .unwrap_or(SurfaceMaterial::Beton)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CtfFlagVisual {
    pub origin: [f32; 3],
    pub yaw: f32,
    pub visible_in_first_person: bool,
    pub dlight: Option<([f32; 3], f32, [f32; 3])>,
}
