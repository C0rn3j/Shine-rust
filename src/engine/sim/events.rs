//! Portable gameplay events emitted by the simulation step for client presentation.

use crate::engine::ctf::{CtfAudioEvent, Team};
use crate::engine::sim::ids::{ActorId, EntityId, PlayerId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchWinner {
    Player(PlayerId),
    Bot(EntityId),
    Team(Team),
    Draw,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FootstepKind {
    Ladder,
    Wade,
    RobotMetal,
    Surface([String; 2]),
    Material(&'static [&'static str]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponAnimCueKind {
    HyperblasterStart,
    HyperblasterStop,
    ShotgunReload,
    GrenadeReload,
    SonicPreshot,
    SonicFly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileImpactKind {
    BotBlood,
    BotOil,
    BrushOrSolid,
    WallHyperblaster,
    Fuse,
    Expired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupEventKind {
    Health { amount: i32 },
    Armor,
    Weapon { weapon_idx: usize },
    Ammo,
    Powerup,
    Medipack,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScoreChangeReason {
    PlayerFrag { victim_name: Vec<u8> },
    Telefrag { count: usize },
    Suicide,
    TeamKill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotVoiceCue {
    Pain(i32),
    Death,
    Drown,
    Gurp,
}

/// One discrete gameplay occurrence produced by the simulation step.
/// Presentation layers consume these to drive audio, particles, decals, camera kicks, and HUD feedback.
#[derive(Clone, Debug, PartialEq)]
pub enum GameplayEvent {
    StopDoorLoop,
    DoorAudio {
        started: bool,
        moving: bool,
        stopped: bool,
        one_shots: Vec<(String, [f32; 3])>,
        active_loops: Vec<(String, [f32; 3])>,
    },
    CameraSnap {
        player_id: PlayerId,
        yaw_deg: f32,
        pitch_deg: Option<f32>,
        reset_origin_spring: bool,
        clear_attack_input: bool,
    },
    BriefingDismissed {
        spawn_pos: [f32; 3],
    },
    PlayerJumped {
        player_id: PlayerId,
        pos: [f32; 3],
    },
    PlayerLanded {
        player_id: PlayerId,
        pos: [f32; 3],
        fall_speed: f32,
        fall_damage: f32,
        tactical_kick: Option<(f32, f32)>,
        ground_jump_sound: Option<String>,
    },
    WaterLevelChanged {
        player_id: PlayerId,
        old_level: u8,
        new_level: u8,
    },
    Footstep {
        player_id: PlayerId,
        kind: FootstepKind,
    },
    PlayerTeleported {
        player_id: PlayerId,
        from: [f32; 3],
        to: [f32; 3],
        dest_yaw_deg: f32,
    },
    JumppadLaunched {
        player_id: PlayerId,
        pos: [f32; 3],
    },
    WeaponSwitchStarted {
        player_id: PlayerId,
        target: usize,
    },
    WeaponSwitched {
        player_id: PlayerId,
        weapon_idx: usize,
    },
    WeaponEmpty {
        player_id: PlayerId,
        weapon_idx: usize,
    },
    WeaponAnimCue {
        player_id: PlayerId,
        weapon_idx: usize,
        cue: WeaponAnimCueKind,
    },
    WeaponFired {
        player_id: PlayerId,
        weapon_idx: usize,
        origin: [f32; 3],
        dir: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        hand_sign: f32,
        is_projectile: bool,
    },
    HitscanHit {
        shooter: PlayerId,
        weapon_idx: usize,
        eye: [f32; 3],
        dir: [f32; 3],
        hit_pos: [f32; 3],
        hit_normal: [f32; 3],
        color: [f32; 3],
        blood: bool,
        oil: bool,
        hit_actor: bool,
        broke_now: bool,
        hit_unbroken_breakable: bool,
        break_sound: Option<String>,
        beam_start: Option<[f32; 3]>,
    },
    PulserSkyBeam {
        shooter: PlayerId,
        barrel: [f32; 3],
        sky_end: [f32; 3],
    },
    ProjectileTrail {
        weapon_idx: usize,
        prev_pos: [f32; 3],
        pos: [f32; 3],
        in_water: bool,
    },
    ProjectileTeleported {
        from: [f32; 3],
        to: [f32; 3],
    },
    ProjectileBounced {
        pos: [f32; 3],
    },
    ProjectileImpactVisual {
        weapon_idx: usize,
        pos: [f32; 3],
        normal: [f32; 3],
        kind: ProjectileImpactKind,
    },
    Explosion {
        weapon_idx: usize,
        pos: [f32; 3],
        color: [f32; 3],
        owner: Option<ActorId>,
        owner_bot: Option<usize>,
    },
    SonicCloudSpawned {
        pos: [f32; 3],
        lifetime: f32,
    },
    SonicBurst {
        pos: [f32; 3],
    },
    SonicQuake {
        player_id: PlayerId,
        quake: f32,
    },
    BreakableDestroyed {
        pos: [f32; 3],
        custom_sound: Option<String>,
    },
    PickupCollected {
        player_id: PlayerId,
        kind: PickupEventKind,
        icon_name: &'static str,
    },
    PowerupRespawned,
    MedipackUsed {
        player_id: PlayerId,
    },
    PlayerDamaged {
        player_id: PlayerId,
        damage: i32,
        remaining_health: i32,
        hit_pos: Option<[f32; 3]>,
        hit_dir: Option<[f32; 3]>,
        directional_kick: Option<(f32, f32)>,
        screen_blood: Option<(f32, [f32; 2])>,
        drowned: bool,
        is_robot: bool,
    },
    TacticalBleedDrop {
        player_id: PlayerId,
        pos: [f32; 3],
        is_robot: bool,
    },
    PlayerDied {
        player_id: PlayerId,
        pos: [f32; 3],
        yaw_deg: f32,
        gibbed: bool,
        drowned: bool,
        is_robot: bool,
        deaths: u32,
        mod_key: &'static str,
        fallback_msg: &'static [u8],
        attacker_name: Option<Vec<u8>>,
    },
    PlayerRespawned {
        player_id: PlayerId,
        feet: [f32; 3],
        yaw_deg: f32,
        telefrag_victims: Vec<Vec<u8>>,
    },
    ScoreChanged {
        actor: ActorId,
        delta: i32,
        new_frags: i32,
        reason: ScoreChangeReason,
    },
    MatchEnded {
        winner: MatchWinner,
        reason_key: &'static str,
    },
    BotFired {
        origin: [f32; 3],
        weapon_idx: usize,
        yaw_deg: f32,
    },
    BotSpawned {
        pos: [f32; 3],
    },
    BotEnvDeath {
        victim_name: Vec<u8>,
    },
    BotKilled {
        attacker_name: Vec<u8>,
        victim_name: Vec<u8>,
        weapon_idx: usize,
        self_kill: bool,
    },
    BotGibbed {
        pos: [f32; 3],
        is_robot: bool,
        model: Vec<u8>,
    },
    BotVoice {
        bot_id: u32,
        pos: [f32; 3],
        model: Vec<u8>,
        voice: BotVoiceCue,
    },
    BotSurfaceSound {
        sound: &'static str,
        pos: [f32; 3],
    },
    CorpseGibbed {
        pos: [f32; 3],
        is_robot: bool,
    },
    BrassBounceSound {
        pos: [f32; 3],
    },
    GibBounceSound {
        pos: [f32; 3],
    },
    ThunderSound {
        gain: f32,
    },
    CtfEvent(CtfAudioEvent),
    DominationCaptured,
    AnnouncerSound {
        path: &'static str,
    },
}
