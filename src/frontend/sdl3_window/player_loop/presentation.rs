//! Client presentation consumer for [`GameplayEvent`] streams.
//!
//! Keeps audio, particles, decals, gibs, shell casings, camera kicks/springs,
//! and HUD/console feedback strictly outside `step_gameplay`.
//! Takes `&MatchState` (immutable) so presentation cannot mutate authoritative state.

use crate::engine::ctf::{CtfAudioEvent, Team};
use crate::engine::sim::{
    BotVoiceCue, FootstepKind, GameplayEvent, PickupEventKind, PlayerCommand, PlayerId,
    ProjectileImpactKind, ScoreChangeReason, WeaponAnimCueKind,
};
use crate::frontend::map_view::{
    BotVoice, ImpactEffect, LoadedMap, SurfaceMarkKind, SurfaceMaterial, WorldEffectKind,
    PLAYER_EYE_HEIGHT,
};

use super::super::audio::{player_pain_filename, SfxPlayer};
use super::super::session::*;
use super::super::*;

/// Abstract audio sink so presentation event handling can be verified headlessly
/// with a [`RecordingAudioSink`] and wired to [`SfxPlayer`] in the live client.
pub(super) trait GameplayAudioSink {
    fn play(&mut self, rel: &str);
    fn play_variant(&mut self, paths: &[&str]);
    fn play_variant_with_gain(&mut self, paths: &[&str], gain: f32);
    fn play_variant_at(&mut self, paths: &[&str], pos: [f32; 3], gain: f32);
    fn play_at(&mut self, rel: &str, pos: [f32; 3], gain: f32);
    fn play_with_gain(&mut self, rel: &str, gain: f32);
    fn play_player_model_sound(&mut self, model: &[u8], filename: &str, gain: f32);
    fn play_player_model_sound_panned(
        &mut self,
        model: &[u8],
        filename: &str,
        gain: f32,
        pan: Option<(f32, f32)>,
    );
    fn play_bot_voice_at(&mut self, bot_id: u32, model: &[u8], voice: BotVoice, pos: [f32; 3]);
    fn spatial_gains(&self, pos: [f32; 3], clip_dist: f32) -> (f32, f32);
    fn stop_door_loop(&mut self);
    fn update_door_sounds(&mut self, sounds: crate::frontend::map_view::DoorSounds);
}

impl GameplayAudioSink for SfxPlayer {
    fn play(&mut self, rel: &str) { SfxPlayer::play(self, rel); }
    fn play_variant(&mut self, paths: &[&str]) { SfxPlayer::play_variant(self, paths); }
    fn play_variant_with_gain(&mut self, paths: &[&str], gain: f32) {
        SfxPlayer::play_variant_with_gain(self, paths, gain);
    }
    fn play_variant_at(&mut self, paths: &[&str], pos: [f32; 3], gain: f32) {
        SfxPlayer::play_variant_at(self, paths, pos, gain);
    }
    fn play_at(&mut self, rel: &str, pos: [f32; 3], gain: f32) {
        SfxPlayer::play_at(self, rel, pos, gain);
    }
    fn play_with_gain(&mut self, rel: &str, gain: f32) {
        SfxPlayer::play_with_gain(self, rel, gain);
    }
    fn play_player_model_sound(&mut self, model: &[u8], filename: &str, gain: f32) {
        SfxPlayer::play_player_model_sound(self, model, filename, gain);
    }
    fn play_player_model_sound_panned(
        &mut self,
        model: &[u8],
        filename: &str,
        gain: f32,
        pan: Option<(f32, f32)>,
    ) {
        SfxPlayer::play_player_model_sound_panned(self, model, filename, gain, pan);
    }
    fn play_bot_voice_at(&mut self, bot_id: u32, model: &[u8], voice: BotVoice, pos: [f32; 3]) {
        SfxPlayer::play_bot_voice_at(self, bot_id, model, voice, pos);
    }
    fn spatial_gains(&self, pos: [f32; 3], clip_dist: f32) -> (f32, f32) {
        SfxPlayer::spatial_gains(self, pos, clip_dist)
    }
    fn stop_door_loop(&mut self) { SfxPlayer::stop_door_loop(self); }
    fn update_door_sounds(&mut self, sounds: crate::frontend::map_view::DoorSounds) {
        SfxPlayer::update_door_sounds(self, sounds);
    }
}

/// Pure summary of presentation side effects produced while consuming a frame's events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct PresentationEffectCounts {
    pub weapon_fire_sounds: usize,
    pub impact_effects_added: usize,
    pub shell_casings_spawned: usize,
    pub world_effects_spawned: usize,
    pub hud_messages_pushed: usize,
    pub console_lines_pushed: usize,
}

/// Outputs produced by presentation consumption that belong to `Sdl3Window` directly.
#[derive(Clone, Debug, Default)]
pub(super) struct PresentationOutput {
    pub camera_snap: Option<(f32, Option<f32>, bool)>,
    pub console_messages: Vec<Vec<u8>>,
    pub counts: PresentationEffectCounts,
}

fn play_weapon_fire_sound_sink(
    audio: &mut impl GameplayAudioSink,
    weapon_idx: usize,
    source: Option<[f32; 3]>,
) {
    if weapon_idx == 7 && source.is_none() {
        return;
    }
    let candidates = weapon_fire_sound_candidates(weapon_idx);
    match source {
        Some(pos) => {
            let gain = if weapon_idx == 7 { 0.8 } else { 1.0 };
            audio.play_variant_at(candidates, pos, gain);
        }
        None => audio.play_variant(candidates),
    }
}

fn play_breakable_sound_sink(
    audio: &mut impl GameplayAudioSink,
    pos: [f32; 3],
    custom: Option<&str>,
) {
    if let Some(custom) = custom {
        audio.play_at(custom, pos, 1.0);
    } else {
        audio.play_variant_at(&["misc/glass_1.wav", "misc/glass_2.wav"], pos, 1.0);
    }
}

fn play_player_pain_sound_sink(
    audio: &mut impl GameplayAudioSink,
    pres: &mut LocalPresentationState,
    model: &[u8],
    health: i32,
) {
    if pres.pain_sound_cooldown <= 0.0 {
        audio.play_player_model_sound(model, player_pain_filename(health), 1.0);
        pres.pain_sound_cooldown = 0.5;
    }
}

fn play_player_death_sound_sink(
    audio: &mut impl GameplayAudioSink,
    model: &[u8],
    gibbed: bool,
    deaths: u32,
) {
    if gibbed {
        let is_robot = model.eq_ignore_ascii_case(b"lr300");
        let sound = if is_robot { "gurp1.wav" } else { "drown.wav" };
        audio.play_player_model_sound(model, sound, 1.0);
        return;
    }
    let variants = ["death1.wav", "death2.wav", "death3.wav"];
    let idx = (deaths as usize) % variants.len();
    audio.play_player_model_sound(model, variants[idx], 1.0);
}

fn push_hud_feed(hud_feed: &mut Vec<(Vec<u8>, f32)>, msg: Vec<u8>, scr_centertime: f32) {
    hud_feed.push((msg, scr_centertime));
    if hud_feed.len() > 4 {
        hud_feed.remove(0);
    }
}

fn mod_key_for_weapon(weapon_idx: usize) -> &'static str {
    match weapon_idx {
        1 => "MOD3",
        2 => "MOD4",
        3 => "MOD6",
        4 => "MOD5",
        5 => "MOD8",
        6 => "MOD9",
        7 => "MOD11",
        8 => "MOD10",
        _ => "MOD2",
    }
}

/// Advances per-frame presentation timers, zoom, springs, and visual-only map effects ONCE per frame.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_presentation_timers(
    map: &mut LoadedMap,
    match_state: &MatchState,
    pres: &mut LocalPresentationState,
    local_player: Option<PlayerId>,
    _cmd: &PlayerCommand,
    frame_dt: f32,
    options: &GameOptionsSettings,
    brass_trail: bool,
    audio: &mut impl GameplayAudioSink,
    now_sec: f32,
) {
    let player = local_player.and_then(|pid| match_state.players.get(pid));
    pres.recoil_kick = (pres.recoil_kick - frame_dt * 6.0).max(0.0);
    pres.muzzle_flash_timer = (pres.muzzle_flash_timer - frame_dt).max(0.0);
    if let Some((_, age)) = &mut pres.last_hud_shot {
        *age += frame_dt;
    }
    if let Some((_, _, ref mut rem)) = pres.damage_indicator {
        *rem = (*rem - frame_dt).max(0.0);
        if *rem <= 0.0 {
            pres.damage_indicator = None;
        }
    }
    if pres.damage_view_kick.2 > 0.0 {
        pres.damage_view_kick.2 = (pres.damage_view_kick.2 - frame_dt).max(0.0);
    }
    pres.step_sound_cooldown = (pres.step_sound_cooldown - frame_dt).max(0.0);
    pres.pain_sound_cooldown = (pres.pain_sound_cooldown - frame_dt).max(0.0);
    if let Some(gain) = map.take_due_thunder(now_sec) {
        audio.play_variant_with_gain(
            &["ambient/dsthund1.wav", "ambient/dsthund2.wav", "ambient/dsthund3.wav"],
            gain,
        );
    }
    map.step_shell_casings(now_sec, frame_dt, brass_trail, options.smoke_trails);
    map.step_debris_fragments(now_sec, frame_dt, options.smoke_trails, options.bullet_marks);
    for pos in map.take_brass_sounds() {
        audio.play_at("weapon/brass.wav", pos, 0.7);
    }
    for pos in map.take_gib_sounds() {
        audio.play_at("misc/gib_sound.wav", pos, 1.0);
    }
    if let Some(p) = player {
        if p.health <= 0 {
            pres.zoom = ViewZoom::default();
        } else {
            pres.zoom.advance(frame_dt);
        }
        if map.player_eyes_in_water_with_eye(p.feet_pos, p.eye_height()) {
            pres.underwater_sound_timer -= frame_dt;
            if pres.underwater_sound_timer <= 0.0 {
                audio.play("player/player_underwater.wav");
                pres.underwater_sound_timer = 12.0;
            }
        } else {
            pres.underwater_sound_timer = 0.0;
        }
        if p.noclip || p.death_cam.is_some() {
            pres.view_weapon_spring.reset();
        } else {
            pres.view_weapon_spring.advance(frame_dt, p.active_weapon);
        }
        let xy_speed = p.velocity[0].hypot(p.velocity[1]);
        pres.bob_xy_speed = (xy_speed + pres.bob_xy_speed) * 0.5;
        pres.view_origin_spring_offset = if p.noclip || p.death_cam.is_some() {
            pres.view_origin_spring.reset();
            pres.last_eye_height = None;
            pres.eye_height_offset = 0.0;
            [0.0; 3]
        } else {
            let target_eye = p.eye_height();
            if let Some(prev_eye) = pres.last_eye_height
                && (target_eye - prev_eye).abs() > 1e-3
            {
                pres.eye_height_offset = (pres.eye_height_offset + (prev_eye - target_eye)).clamp(-24.0, 24.0);
            }
            pres.last_eye_height = Some(target_eye);
            let step = 200.0 * frame_dt; // 20 units in 0.1s (OG landChange transition without int truncation)
            if pres.eye_height_offset.abs() <= step {
                pres.eye_height_offset = 0.0;
            } else {
                pres.eye_height_offset -= pres.eye_height_offset.signum() * step;
            }
            pres.view_origin_spring.step(p.feet_pos, p.velocity, frame_dt)
        };
    }
    pres.impacts.retain_mut(|imp| {
        imp.ttl -= frame_dt;
        imp.ttl > 0.0
    });
    map.step_surface_flares(now_sec);
    map.emit_corpse_flows(options.show_blood && options.bullet_marks);
}

/// Consumes a batch of [`GameplayEvent`]s into audio, particles, decals, springs, and HUD state.
#[allow(clippy::too_many_arguments)]
pub(super) fn consume_presentation_events(
    map: &mut LoadedMap,
    match_state: &MatchState,
    pres: &mut LocalPresentationState,
    local_player: Option<PlayerId>,
    events: &[GameplayEvent],
    options: &GameOptionsSettings,
    cartridge_case_time: f32,
    view_fov_x: f32,
    loc: &LocalizationTable,
    hud_feed: &mut Vec<(Vec<u8>, f32)>,
    scr_centertime: f32,
    audio: &mut impl GameplayAudioSink,
    now_sec: f32,
) -> PresentationOutput {
    let mut out = PresentationOutput::default();
    let mut pending_fall: Option<f32> = None;
    let is_local = |pid: PlayerId| local_player == Some(pid);
    let local_state = local_player.and_then(|pid| match_state.players.get(pid));
    let local_model = local_state.map(|p| p.player_model.as_slice()).unwrap_or(b"baster");

    for ev in events {
        match ev {
            GameplayEvent::StopDoorLoop => {
                audio.stop_door_loop();
            }
            GameplayEvent::DoorAudio {
                started,
                moving,
                stopped,
                one_shots,
                active_loops,
            } => {
                audio.update_door_sounds(crate::frontend::map_view::DoorSounds {
                    started: *started,
                    moving: *moving,
                    stopped: *stopped,
                    one_shots: one_shots.clone(),
                    active_loops: active_loops.clone(),
                    crush_damage: 0,
                });
            }
            GameplayEvent::CameraSnap {
                player_id,
                yaw_deg,
                pitch_deg,
                reset_origin_spring,
                clear_attack_input,
            } => {
                if !is_local(*player_id) {
                    continue;
                }
                if *reset_origin_spring {
                    pres.view_origin_spring.reset();
                    pres.view_origin_spring_offset = [0.0; 3];
                    pres.last_eye_height = None;
                    pres.eye_height_offset = 0.0;
                }
                out.camera_snap = Some((*yaw_deg, *pitch_deg, *clear_attack_input));
            }
            GameplayEvent::BriefingDismissed { spawn_pos } => {
                map.spawn_player_burst(*spawn_pos);
                out.counts.world_effects_spawned += 1;
                audio.play_variant(&["coment/fight.wav", "coment/start.wav", "coment/gamebegin.wav"]);
            }
            GameplayEvent::PlayerJumped { player_id, pos } => {
                let model = match_state
                    .players
                    .get(*player_id)
                    .map_or(local_model, |p| p.player_model.as_slice());
                if is_local(*player_id) {
                    audio.play_player_model_sound(model, "jump.wav", 1.0);
                } else {
                    audio.play_at("player/jump.wav", *pos, 0.8);
                }
            }
            GameplayEvent::PlayerLanded {
                player_id,
                fall_speed,
                fall_damage,
                tactical_kick,
                ground_jump_sound,
                ..
            } => {
                if !is_local(*player_id) {
                    continue;
                }
                pending_fall = Some(*fall_speed);
                if let Some((pk, rk)) = tactical_kick {
                    pres.damage_view_kick = (*pk, *rk, 0.5);
                }
                if *fall_damage > 10.0 {
                    audio.play_player_model_sound(local_model, "pain_2.wav", 1.0);
                } else if *fall_damage > 7.0 {
                    audio.play_player_model_sound(local_model, "pain_1.wav", 1.0);
                }
                if let Some(snd) = ground_jump_sound {
                    audio.play(snd);
                }
            }
            GameplayEvent::WaterLevelChanged { player_id, old_level, new_level } => {
                if !is_local(*player_id) {
                    continue;
                }
                if *old_level == 0 && *new_level > 0 {
                    audio.play("player/water_in.wav");
                } else if *old_level > 0 && *new_level == 0 {
                    audio.play("player/water_out.wav");
                }
                if *old_level < 3 && *new_level == 3 {
                    audio.play("player/water_in.wav");
                } else if *old_level == 3 && *new_level < 3 {
                    audio.play("player/water_out.wav");
                }
            }
            GameplayEvent::Footstep { player_id, kind } => {
                if !is_local(*player_id) {
                    continue;
                }
                match kind {
                    FootstepKind::Ladder => {
                        if pres.step_sound_cooldown <= 0.0 {
                            audio.play("Player/StepLadder.wav");
                            pres.step_sound_cooldown = 0.35;
                        }
                    }
                    FootstepKind::Wade => audio.play("player/stepwade.wav"),
                    FootstepKind::RobotMetal => {
                        audio.play_variant(SurfaceMaterial::Metal.footstep_sounds());
                    }
                    FootstepKind::Surface(pair) => {
                        let refs = [pair[0].as_str(), pair[1].as_str()];
                        audio.play_variant(&refs);
                    }
                    FootstepKind::Material(sounds) => {
                        audio.play_variant(sounds);
                    }
                }
            }
            GameplayEvent::PlayerTeleported { from, to, .. } => {
                audio.play("misc/tele_in.wav");
                audio.play("misc/tele_out.wav");
                for pos in [
                    [from[0], from[1], from[2] + 28.0],
                    [to[0], to[1], to[2] + 28.0],
                ] {
                    map.spawn_world_effect(WorldEffectKind::TeleOut, pos, None, now_sec);
                    pres.impacts.push(ImpactEffect {
                        smoke_variant: None,
                        sprite: Default::default(),
                        pos,
                        beam_start: None,
                        color: [0.45, 0.85, 1.0],
                        ttl: 0.45,
                        size: 16.0,
                        blood: false,
                        oil: false,
                        weapon_idx: None,
                    });
                    out.counts.world_effects_spawned += 1;
                    out.counts.impact_effects_added += 1;
                }
            }
            GameplayEvent::JumppadLaunched { player_id, pos } => {
                if is_local(*player_id) {
                    audio.play("misc/jumppad_1.wav");
                } else {
                    audio.play_at("misc/jumppad_1.wav", *pos, 0.8);
                }
            }
            GameplayEvent::WeaponSwitchStarted { .. } => {}
            GameplayEvent::WeaponSwitched { player_id, .. } => {
                if is_local(*player_id) {
                    audio.play("weapon/change.wav");
                }
            }
            GameplayEvent::WeaponEmpty { player_id, .. } => {
                if is_local(*player_id) {
                    audio.play("weapon/noammo.wav");
                }
            }
            GameplayEvent::WeaponAnimCue { player_id, cue, .. } => {
                if !is_local(*player_id) && !matches!(cue, WeaponAnimCueKind::SonicPreshot) {
                    continue;
                }
                match cue {
                    WeaponAnimCueKind::HyperblasterStart => audio.play("weapon/hyperblaster/start_1.wav"),
                    WeaponAnimCueKind::HyperblasterStop => audio.play("weapon/hyperblaster/stop.wav"),
                    WeaponAnimCueKind::ShotgunReload => audio.play("weapon/shotgun/shotgun_reload.wav"),
                    WeaponAnimCueKind::GrenadeReload => audio.play("weapon/gl/reload.wav"),
                    WeaponAnimCueKind::SonicPreshot => {
                        map.trigger_sonic_preshot(now_sec);
                        audio.play("weapon/supersonic/shot.wav");
                        out.counts.weapon_fire_sounds += 1;
                    }
                    WeaponAnimCueKind::SonicFly => audio.play("weapon/supersonic/fly.wav"),
                }
            }
            GameplayEvent::WeaponFired {
                player_id,
                weapon_idx,
                origin,
                dir,
                right: _,
                up: _,
                hand_sign: _,
                is_projectile,
            } => {
                let local = is_local(*player_id);
                if local {
                    pres.recoil_kick = 1.0;
                    pres.muzzle_flash_timer = 0.06;
                    pres.last_hud_shot = Some((*weapon_idx, 0.0));
                    if *weapon_idx != 8 {
                        play_weapon_fire_sound_sink(audio, *weapon_idx, None);
                        out.counts.weapon_fire_sounds += 1;
                    }
                } else if *weapon_idx != 8 {
                    play_weapon_fire_sound_sink(audio, *weapon_idx, Some(*origin));
                    out.counts.weapon_fire_sounds += 1;
                }
                if !is_projectile
                    && options.shell_ejection
                    && cartridge_case_time > 0.0
                    && matches!(weapon_idx, 0 | 1 | 2 | 4)
                {
                    let (owner_origin, owner_angles) = if let Some(p) = match_state.players.get(*player_id) {
                        // OG ClientEject*ShellCasing (0x10016810 / 0x100163d0) uses entity origin + renderAngles
                        // (Quake yaw: 0=+X, 90=+Y; native aim_yaw_deg: 0=+Y).
                        (p.feet_pos, [p.aim_pitch_deg, p.aim_yaw_deg + 90.0, 0.0])
                    } else {
                        (
                            [origin[0], origin[1], origin[2] - PLAYER_EYE_HEIGHT],
                            [(-dir[2]).clamp(-1.0, 1.0).asin().to_degrees(), dir[1].atan2(dir[0]).to_degrees(), 0.0],
                        )
                    };
                    map.spawn_shell_casing(
                        owner_origin,
                        owner_angles,
                        now_sec,
                        cartridge_case_time,
                        *weapon_idx == 2,
                        true,
                    );
                    out.counts.shell_casings_spawned += 1;
                }
            }
            GameplayEvent::HitscanHit {
                shooter,
                weapon_idx,
                eye,
                dir,
                hit_pos,
                hit_normal,
                color,
                blood,
                oil,
                hit_actor,
                broke_now,
                hit_unbroken_breakable,
                break_sound,
                beam_start,
            } => {
                let resolved_beam_start = if beam_start.is_some() {
                    *beam_start
                } else if matches!(weapon_idx, 1 | 7)
                    && let Some(p) = match_state.players.get(*shooter)
                {
                    let (fwd, basis_right, up) = crate::frontend::map_view::camera_axes(p.aim_yaw_deg, p.aim_pitch_deg);
                    let fire_elapsed = p.weapon_fire_animation.and_then(|(w, e)| (w == *weapon_idx).then_some(e));
                    let release_elapsed = match weapon_idx {
                        1 => p.machinegun_release_elapsed,
                        7 => p.elektra_release_elapsed,
                        _ => None,
                    };
                    Some(map.view_weapon_barrel_world_pos(
                        *weapon_idx,
                        crate::frontend::map_view::CameraBasis {
                            eye: *eye, fwd, right: basis_right, up, fov_x: view_fov_x,
                        },
                        crate::frontend::map_view::ViewWeaponPose {
                            fire_elapsed, release_elapsed, shotgun_reload: p.ammo[2] > 0,
                        },
                    ))
                } else {
                    None
                };
                let mut smoke = None;
                if *broke_now {
                    play_breakable_sound_sink(audio, *hit_pos, break_sound.as_deref());
                }
                if !blood && !oil && !hit_actor {
                    if !hit_unbroken_breakable {
                        map.trigger_surface_flare_at_point(*hit_pos, 8.0, now_sec);
                    }
                    if matches!(weapon_idx, 0 | 1 | 2 | 4) {
                        smoke = Some(map.bullet_impact(
                            *dir,
                            *hit_pos,
                            *hit_normal,
                            now_sec,
                            options.bullet_marks,
                            !*broke_now,
                        ));
                    } else if *weapon_idx != 7 {
                        map.project_surface_mark(
                            *hit_pos,
                            *hit_normal,
                            8.0,
                            SurfaceMarkKind::Bullet,
                            [1.0; 4],
                        );
                    }
                    if *weapon_idx != 7 {
                        map.spawn_bullet_water_bubbles(*eye, *hit_pos, now_sec);
                    }
                    if matches!(weapon_idx, 0 | 1 | 2 | 4) && !broke_now {
                        audio.play_variant_at(
                            &["weapon/ricochet1.wav", "weapon/ricochet2.wav"],
                            *hit_pos,
                            0.35,
                        );
                    }
                } else if (*blood || *oil) && !broke_now && options.show_blood {
                    map.splatter_blood_nearby(*hit_pos, *dir, *oil);
                }
                if *weapon_idx == 7 && let Some(start) = resolved_beam_start {
                    map.spawn_pulser_ribbon_and_mark(start, *hit_pos, *hit_normal, now_sec);
                    out.counts.world_effects_spawned += 1;
                }
                let is_shotgun = *weapon_idx == 2;
                pres.impacts.push(ImpactEffect {
                    smoke_variant: smoke.map(|s| s.1),
                    sprite: Default::default(),
                    pos: smoke.map_or(*hit_pos, |s| s.0),
                    beam_start: if *weapon_idx == 7 { None } else { resolved_beam_start },
                    color: *color,
                    ttl: if *blood || *oil || smoke.is_some() { 1.0 } else { 0.35 },
                    size: if *blood || *oil {
                        1.5
                    } else if is_shotgun {
                        3.0
                    } else {
                        3.5
                    },
                    blood: *blood,
                    oil: *oil,
                    weapon_idx: Some(*weapon_idx),
                });
                out.counts.impact_effects_added += 1;
            }
            GameplayEvent::PulserSkyBeam { shooter, barrel, sky_end } => {
                let resolved_barrel = match_state
                    .players
                    .get(*shooter)
                    .map(|p| {
                        let (fwd, basis_right, up) = crate::frontend::map_view::camera_axes(p.aim_yaw_deg, p.aim_pitch_deg);
                        let fire_elapsed = p.weapon_fire_animation.and_then(|(w, e)| (w == 7).then_some(e));
                        map.view_weapon_barrel_world_pos(
                            7,
                            crate::frontend::map_view::CameraBasis {
                                eye: *barrel, fwd, right: basis_right, up, fov_x: view_fov_x,
                            },
                            crate::frontend::map_view::ViewWeaponPose {
                                fire_elapsed, release_elapsed: p.elektra_release_elapsed, shotgun_reload: p.ammo[2] > 0,
                            },
                        )
                    })
                    .unwrap_or(*barrel);
                map.spawn_world_effect(
                    WorldEffectKind::PulserRibbon,
                    resolved_barrel,
                    Some(*sky_end),
                    now_sec,
                );
                out.counts.world_effects_spawned += 1;
            }
            GameplayEvent::ProjectileTrail { weapon_idx, prev_pos, pos, in_water } => {
                if *in_water {
                    // OG ClientSpawnProjectileSmokeTrail (0x10007ce0): media->trailRadius * 0.25f.
                    let spacing = if *weapon_idx == 3 { 12.5 } else { 16.0 };
                    map.spawn_water_bubbles_along_segment(*prev_pos, *pos, spacing, now_sec);
                } else if options.smoke_trails {
                    let (radius, life) = if *weapon_idx == 3 { (50.0, 1.5) } else { (64.0, 2.0) };
                    map.spawn_smoke_puff(*pos, radius, now_sec, life);
                }
            }
            GameplayEvent::ProjectileTeleported { from, to } => {
                audio.play_at("misc/tele_in.wav", *from, 0.8);
                audio.play_at("misc/tele_out.wav", *to, 0.8);
                map.spawn_world_effect(WorldEffectKind::TeleOut, *from, None, now_sec);
                map.spawn_world_effect(WorldEffectKind::TeleOut, *to, None, now_sec);
                out.counts.world_effects_spawned += 2;
            }
            GameplayEvent::ProjectileBounced { pos } => {
                audio.play_variant_at(
                    &["weapon/gl/Hgrenb1a.wav", "weapon/gl/Hgrenb2a.wav"],
                    *pos,
                    1.0,
                );
            }
            GameplayEvent::ProjectileImpactVisual { weapon_idx, pos, normal, kind } => match kind {
                ProjectileImpactKind::BotBlood | ProjectileImpactKind::BotOil => {
                    let robotic = *kind == ProjectileImpactKind::BotOil;
                    pres.impacts.push(ImpactEffect {
                        smoke_variant: None,
                        sprite: Default::default(),
                        pos: *pos,
                        beam_start: None,
                        color: if robotic { [0.08, 0.07, 0.05] } else { [0.55, 0.015, 0.01] },
                        ttl: 1.0,
                        size: 1.5,
                        blood: !robotic,
                        oil: robotic,
                        weapon_idx: Some(*weapon_idx),
                    });
                    out.counts.impact_effects_added += 1;
                    if matches!(weapon_idx, 3 | 5) {
                        map.spawn_explosion_sprays(*pos, *normal, *weapon_idx, now_sec);
                        map.spawn_explosion_debris(*pos, *normal, *weapon_idx, now_sec);
                    }
                }
                ProjectileImpactKind::BrushOrSolid => {
                    let (mark_kind, mark_rad) = match weapon_idx {
                        3 => (SurfaceMarkKind::Burn, 30.0),
                        5 => (SurfaceMarkKind::Burn, 50.0),
                        6 => (SurfaceMarkKind::HyperBlaster, 16.0),
                        _ => (SurfaceMarkKind::Bullet, 8.0),
                    };
                    map.project_surface_mark(*pos, *normal, mark_rad, mark_kind, [1.0; 4]);
                    if *weapon_idx == 6 {
                        map.spawn_hb_exp_wave(*pos, *normal, now_sec);
                    }
                    if matches!(weapon_idx, 3 | 5 | 6) {
                        map.spawn_explosion_sprays(*pos, *normal, *weapon_idx, now_sec);
                        map.spawn_explosion_debris(*pos, *normal, *weapon_idx, now_sec);
                    }
                }
                ProjectileImpactKind::WallHyperblaster => {
                    map.trigger_surface_flare_at_point(*pos, 30.0, now_sec);
                    map.project_surface_mark(*pos, *normal, 16.0, SurfaceMarkKind::HyperBlaster, [1.0; 4]);
                    map.spawn_hb_exp_wave(*pos, *normal, now_sec);
                }
                ProjectileImpactKind::Fuse => {
                    map.trigger_surface_flare_at_point(*pos, 30.0, now_sec);
                    map.project_surface_mark(*pos, *normal, 30.0, SurfaceMarkKind::Burn, [1.0; 4]);
                    map.spawn_explosion_sprays(*pos, *normal, *weapon_idx, now_sec);
                    map.spawn_explosion_debris(*pos, *normal, *weapon_idx, now_sec);
                }
                ProjectileImpactKind::Expired => {
                    map.spawn_explosion_sprays(*pos, *normal, *weapon_idx, now_sec);
                    map.spawn_explosion_debris(*pos, *normal, *weapon_idx, now_sec);
                }
            },
            GameplayEvent::Explosion { weapon_idx, pos, color, .. } => {
                pres.impacts.push(ImpactEffect {
                    smoke_variant: None,
                    sprite: Default::default(),
                    pos: *pos,
                    beam_start: None,
                    color: *color,
                    ttl: 0.45,
                    size: if *weapon_idx == 6 { 5.5 } else { 12.0 },
                    blood: false,
                    oil: false,
                    weapon_idx: Some(*weapon_idx),
                });
                out.counts.impact_effects_added += 1;
                match weapon_idx {
                    3 => audio.play_variant_at(&["weapon/gl/expl.wav", "weapon/gl/expl_1.wav"], *pos, 1.0),
                    5 => audio.play_variant_at(&["weapon/rl/rl_expl_1.wav", "weapon/rl/rl_expl_2.wav"], *pos, 1.0),
                    6 => audio.play_variant_at(&["weapon/hyperblaster/expl.wav", "weapon/hyperblaster/expl_2.wav"], *pos, 1.0),
                    _ => {}
                }
            }
            GameplayEvent::SonicCloudSpawned { pos, lifetime } => {
                map.spawn_sonic_cloud(*pos, *lifetime);
                out.counts.world_effects_spawned += 1;
            }
            GameplayEvent::SonicBurst { pos } => {
                map.spawn_world_effect(WorldEffectKind::ShockWave, *pos, None, now_sec);
                audio.play_at("weapon/supersonic/expl.wav", *pos, 1.0);
                out.counts.world_effects_spawned += 1;
            }
            GameplayEvent::SonicQuake { player_id, quake } => {
                if is_local(*player_id) {
                    pres.recoil_kick = pres.recoil_kick.max((*quake / 400.0).min(8.0));
                }
            }
            GameplayEvent::BreakableDestroyed { pos, custom_sound } => {
                play_breakable_sound_sink(audio, *pos, custom_sound.as_deref());
            }
            GameplayEvent::PickupCollected { player_id, kind, icon_name } => {
                if !is_local(*player_id) {
                    continue;
                }
                match kind {
                    PickupEventKind::Health { amount } => {
                        let wav = if *amount >= 100 {
                            "items/mega_pickup.wav"
                        } else if *amount >= 25 {
                            "items/midh_pickup.wav"
                        } else {
                            "items/mh_pickup.wav"
                        };
                        audio.play(wav);
                    }
                    PickupEventKind::Armor => audio.play("items/ar_pickup.wav"),
                    PickupEventKind::Weapon { .. } => audio.play("weapon/w_pickup.wav"),
                    PickupEventKind::Ammo | PickupEventKind::Medipack => {
                        audio.play("items/am_pickup.wav");
                    }
                    PickupEventKind::Powerup => {}
                }
                pres.pickup_hud.notify(icon_name);
            }
            GameplayEvent::PowerupRespawned => {
                audio.play_variant(&["items/poweruprespawn.wav", "items/poweruprespawn1.wav"]);
            }
            GameplayEvent::MedipackUsed { player_id } => {
                if is_local(*player_id) {
                    audio.play("items/m_use.wav");
                }
            }
            GameplayEvent::PlayerDamaged {
                player_id,
                damage,
                remaining_health,
                hit_pos,
                hit_dir,
                directional_kick,
                screen_blood,
                drowned,
                is_robot,
            } => {
                if options.show_blood && !drowned {
                    if is_local(*player_id) {
                        if let Some((amt, dir)) = screen_blood {
                            map.trigger_screen_blood_ex(now_sec, *amt, *dir);
                        } else if *damage > 0 {
                            map.trigger_screen_blood(now_sec);
                        }
                    }
                    if let (Some(hp), Some(hd)) = (hit_pos, hit_dir) {
                        map.splatter_blood_nearby(*hp, *hd, *is_robot);
                    }
                }
                if !is_local(*player_id) {
                    continue;
                }
                if let Some((pk, rk)) = directional_kick {
                    pres.damage_view_kick = (*pk, *rk, 0.5);
                    pres.damage_indicator = Some((*pk, *rk, 0.75));
                }
                if *drowned {
                    let gurp = if (*damage / 2) % 2 == 0 { "gurp2.wav" } else { "gurp1.wav" };
                    audio.play_player_model_sound(local_model, gurp, 1.0);
                } else {
                    play_player_pain_sound_sink(audio, pres, local_model, *remaining_health);
                }
            }
            GameplayEvent::TacticalBleedDrop { pos, is_robot, .. } => {
                if options.show_blood {
                    let kind = if *is_robot { SurfaceMarkKind::Oil } else { SurfaceMarkKind::Blood };
                    map.project_surface_mark(*pos, [0.0, 0.0, 1.0], 10.0, kind, [1.0; 4]);
                }
            }
            GameplayEvent::PlayerDied {
                player_id,
                pos,
                gibbed,
                drowned,
                is_robot,
                deaths,
                mod_key,
                fallback_msg,
                attacker_name,
                ..
            } => {
                if options.show_blood && *gibbed && options.gibs {
                    map.spawn_player_gibs_ex(*pos, *is_robot);
                    map.splatter_blood_nearby([pos[0], pos[1], pos[2] + 24.0], [0.0, 0.0, -1.0], *is_robot);
                } else if options.show_blood && !drowned {
                    map.spawn_blood_flow(*pos, *is_robot);
                }
                let model = match_state
                    .players
                    .get(*player_id)
                    .map_or(local_model, |p| p.player_model.as_slice());
                if is_local(*player_id) {
                    if *drowned {
                        audio.play_player_model_sound(model, "drown.wav", 1.0);
                    } else {
                        play_player_death_sound_sink(audio, model, *gibbed, *deaths);
                    }
                }
                if !fallback_msg.is_empty() || attacker_name.is_some() {
                    let mod_txt = loc.get_or(mod_key, fallback_msg);
                    let msg = if let Some(kname) = attacker_name {
                        concat_bytes(&[mod_txt, b" ", kname])
                    } else {
                        mod_txt.to_vec()
                    };
                    out.console_messages.push(msg);
                    out.counts.console_lines_pushed += 1;
                }
            }
            GameplayEvent::PlayerRespawned { player_id, feet, telefrag_victims, .. } => {
                map.spawn_player_burst(*feet);
                out.counts.world_effects_spawned += 1;
                if !telefrag_victims.is_empty() {
                    let mod_txt = loc.get_or("MOD16", b"was telefragged");
                    for vname in telefrag_victims {
                        push_hud_feed(hud_feed, concat_bytes(&[vname, b" ", mod_txt]), scr_centertime);
                        out.counts.hud_messages_pushed += 1;
                    }
                }
                if is_local(*player_id) {
                    pres.reset_for_respawn();
                    audio.play("misc/spawn.wav");
                } else {
                    audio.play_at("misc/spawn.wav", *feet, 0.8);
                }
            }
            GameplayEvent::ScoreChanged { actor, reason, .. } => {
                if let ScoreChangeReason::PlayerFrag { victim_name } = reason
                    && local_player.is_some_and(|lp| *actor == crate::engine::sim::ActorId::Player(lp))
                {
                    push_hud_feed(hud_feed, concat_bytes(&[b"You fragged ", victim_name]), scr_centertime);
                    out.counts.hud_messages_pushed += 1;
                }
            }
            GameplayEvent::MatchEnded { .. } => {}
            GameplayEvent::BotFired { origin, weapon_idx, yaw_deg } => {
                play_weapon_fire_sound_sink(audio, *weapon_idx, Some(*origin));
                if options.shell_ejection && cartridge_case_time > 0.0 && matches!(weapon_idx, 0 | 1 | 2 | 4) {
                    let owner_origin = [origin[0], origin[1], origin[2] - PLAYER_EYE_HEIGHT];
                    map.spawn_shell_casing(
                        owner_origin,
                        [0.0, *yaw_deg, 0.0],
                        now_sec,
                        cartridge_case_time,
                        *weapon_idx == 2,
                        true,
                    );
                    out.counts.shell_casings_spawned += 1;
                }
            }
            GameplayEvent::BotSpawned { pos } => {
                audio.play_at("misc/spawn.wav", *pos, 1.0);
                map.spawn_world_effect(WorldEffectKind::PlayerSpawn, *pos, None, now_sec);
                out.counts.world_effects_spawned += 1;
            }
            GameplayEvent::BotEnvDeath { victim_name } => {
                let mod_txt = loc.get_or("MOD1", b"died");
                push_hud_feed(hud_feed, concat_bytes(&[victim_name, b" ", mod_txt]), scr_centertime);
                out.counts.hud_messages_pushed += 1;
            }
            GameplayEvent::BotKilled { attacker_name, victim_name, weapon_idx, self_kill } => {
                let msg = if *self_kill {
                    let mod_txt = loc.get_or("MOD19", b"killed self");
                    concat_bytes(&[attacker_name, b" ", mod_txt])
                } else {
                    let mod_txt = loc.get_or(mod_key_for_weapon(*weapon_idx), b"killed");
                    concat_bytes(&[victim_name, b" ", mod_txt, b" ", attacker_name])
                };
                push_hud_feed(hud_feed, msg, scr_centertime);
                out.counts.hud_messages_pushed += 1;
            }
            GameplayEvent::BotGibbed { pos, is_robot, model } => {
                let source = [pos[0], pos[1], pos[2] + PLAYER_EYE_HEIGHT];
                let sound = if *is_robot { "gurp1.wav" } else { "drown.wav" };
                let (l, r) = audio.spatial_gains(source, 1000.0);
                let max_lr = l.max(r);
                if max_lr > 0.001 {
                    let pan = ((l - r).abs() >= 0.02).then_some((l / max_lr, r / max_lr));
                    audio.play_player_model_sound_panned(model, sound, max_lr, pan);
                }
                if options.gibs && options.show_blood {
                    map.spawn_player_gibs_ex(*pos, *is_robot);
                }
            }
            GameplayEvent::BotVoice { bot_id, pos, model, voice } => {
                let mapped = match voice {
                    BotVoiceCue::Pain(hp) => BotVoice::Pain(*hp),
                    BotVoiceCue::Death => BotVoice::Death,
                    BotVoiceCue::Drown => BotVoice::Drown,
                    BotVoiceCue::Gurp => BotVoice::Gurp,
                };
                audio.play_bot_voice_at(*bot_id, model, mapped, *pos);
            }
            GameplayEvent::BotSurfaceSound { sound, pos } => {
                audio.play_at(sound, *pos, 0.85);
            }
            GameplayEvent::CorpseGibbed { pos, is_robot } => {
                let source = [pos[0], pos[1], pos[2] + PLAYER_EYE_HEIGHT];
                let (model, sound): (&[u8], &str) =
                    if *is_robot { (b"lr300", "gurp1.wav") } else { (b"default", "drown.wav") };
                let (l, r) = audio.spatial_gains(source, 1000.0);
                let max_lr = l.max(r);
                if max_lr > 0.001 {
                    let pan = ((l - r).abs() >= 0.02).then_some((l / max_lr, r / max_lr));
                    audio.play_player_model_sound_panned(model, sound, max_lr, pan);
                }
                if options.gibs && options.show_blood {
                    map.spawn_player_gibs_ex(*pos, *is_robot);
                }
            }
            GameplayEvent::BrassBounceSound { pos } => {
                audio.play_at("weapon/brass.wav", *pos, 0.7);
            }
            GameplayEvent::GibBounceSound { pos } => {
                audio.play_at("misc/gib_sound.wav", *pos, 1.0);
            }
            GameplayEvent::ThunderSound { gain } => {
                audio.play_variant_with_gain(
                    &["ambient/dsthund1.wav", "ambient/dsthund2.wav", "ambient/dsthund3.wav"],
                    *gain,
                );
            }
            GameplayEvent::CtfEvent(ctf_ev) => {
                let gain = if matches!(ctf_ev, CtfAudioEvent::FlagTaken) { 0.8 } else { 1.0 };
                let sound = match ctf_ev.sound(Team::Blue) {
                    "coment/blueretflag.wav" => "coment/blueret.wav",
                    "coment/redretflag.wav" => "coment/redret.wav",
                    other => other,
                };
                audio.play_with_gain(sound, gain);
            }
            GameplayEvent::DominationCaptured => {
                audio.play_with_gain("teamplay/flagcapture.wav", 0.8);
            }
            GameplayEvent::AnnouncerSound { path } => {
                audio.play(path);
            }
        }
    }

    if let Some(speed) = pending_fall
        && let Some(p) = local_state.filter(|p| !p.noclip && p.death_cam.is_none())
    {
        pres.view_origin_spring.land(speed);
        pres.view_weapon_spring.land(speed, p.active_weapon);
    }

    out
}

struct FilteringAudioSink<'a> {
    inner: &'a mut SfxPlayer,
    mute_all: bool,
}

impl GameplayAudioSink for FilteringAudioSink<'_> {
    fn play(&mut self, rel: &str) { if !self.mute_all { self.inner.play(rel); } }
    fn play_variant(&mut self, paths: &[&str]) { if !self.mute_all { self.inner.play_variant(paths); } }
    fn play_variant_with_gain(&mut self, paths: &[&str], gain: f32) {
        if !self.mute_all { self.inner.play_variant_with_gain(paths, gain); }
    }
    fn play_variant_at(&mut self, paths: &[&str], pos: [f32; 3], gain: f32) {
        if !self.mute_all { self.inner.play_variant_at(paths, pos, gain); }
    }
    fn play_at(&mut self, rel: &str, pos: [f32; 3], gain: f32) {
        if !self.mute_all { self.inner.play_at(rel, pos, gain); }
    }
    fn play_with_gain(&mut self, rel: &str, gain: f32) {
        if !self.mute_all { self.inner.play_with_gain(rel, gain); }
    }
    fn play_player_model_sound(&mut self, model: &[u8], filename: &str, gain: f32) {
        if !self.mute_all { self.inner.play_player_model_sound(model, filename, gain); }
    }
    fn play_player_model_sound_panned(&mut self, model: &[u8], filename: &str, gain: f32, pan: Option<(f32, f32)>) {
        if !self.mute_all { self.inner.play_player_model_sound_panned(model, filename, gain, pan); }
    }
    fn play_bot_voice_at(&mut self, bot_id: u32, model: &[u8], voice: BotVoice, pos: [f32; 3]) {
        if !self.mute_all { self.inner.play_bot_voice_at(bot_id, model, voice, pos); }
    }
    fn spatial_gains(&self, pos: [f32; 3], clip_dist: f32) -> (f32, f32) {
        self.inner.spatial_gains(pos, clip_dist)
    }
    fn stop_door_loop(&mut self) { self.inner.stop_door_loop(); }
    fn update_door_sounds(&mut self, sounds: crate::frontend::map_view::DoorSounds) {
        if self.mute_all { self.inner.stop_door_loop(); } else { self.inner.update_door_sounds(sounds); }
    }
}

impl Sdl3Window {
    /// Applies a frame's [`GameplayEvent`]s to camera, audio, particles, and HUD/console feedback.
    pub(in crate::frontend::sdl3_window) fn consume_gameplay_events(
        &mut self,
        events: Vec<GameplayEvent>,
        frame_dt: f32,
        cmd: &PlayerCommand,
    ) {
        let now_sec = self.start_time.elapsed().as_secs_f32();
        let no_sound = self.cvar_bool("cg_nosound", false);
        let no_steps = self.cvar_bool("cg_nostepsounds", false) || self.cvar_bool("cg_nofootsteps", false);
        let filtered_events: Vec<GameplayEvent>;
        let events_slice = if no_steps {
            filtered_events = events
                .into_iter()
                .filter(|ev| !matches!(ev, GameplayEvent::Footstep { .. }))
                .collect();
            &filtered_events
        } else {
            &events
        };
        let (camera_snap, console_messages) = if let (Some(map), Some(sess)) =
            (&mut self.active_map, &mut self.game_session)
        {
            let mut audio = FilteringAudioSink { inner: &mut self.sfx, mute_all: no_sound };
            if frame_dt > 0.0 {
                apply_presentation_timers(
                    map,
                    &sess.match_state,
                    &mut sess.presentation,
                    Some(sess.local_player_id),
                    cmd,
                    frame_dt,
                    &self.game_options,
                    self.brass_trail,
                    &mut audio,
                    now_sec,
                );
            }
            let out = consume_presentation_events(
                map,
                &sess.match_state,
                &mut sess.presentation,
                Some(sess.local_player_id),
                events_slice,
                &self.game_options,
                self.cartridge_case_time,
                self.display_settings.fov as f32,
                &self.sub_menu.localization,
                &mut self.hud_feed,
                self.scr_centertime,
                &mut audio,
                now_sec,
            );
            (out.camera_snap, out.console_messages)
        } else {
            (None, Vec::new())
        };

        if let Some((yaw, pitch, clear_attack)) = camera_snap {
            self.cam_yaw = yaw;
            if let Some(p) = pitch {
                self.cam_pitch = p;
            }
            if clear_attack {
                self.mouse_left_held = false;
                self.input_accumulator
                    .release(crate::engine::sim::CommandButtons::ATTACK);
            }
        }

        if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) {
            let p = sess.local_player();
            self.cam_pos = [
                p.feet_pos[0],
                p.feet_pos[1],
                p.feet_pos[2] + p.eye_height(),
            ];
            if !no_sound && frame_dt > 0.0 && sess.match_state.briefing_text.is_none() && (!p.noclip || p.death_cam.is_some()) {
                self.sfx.set_listener(self.cam_pos, self.cam_yaw);
                let (ambient_one_shots, mut ambient_loops) =
                    map.step_target_speakers(self.cam_pos, frame_dt);
                for (path, gain, pos) in ambient_one_shots {
                    let pan = pos.map(|pt| self.sfx.spatial_pan(pt));
                    self.sfx.play_with_gain_panned(&path, gain, pan);
                }
                let (rot_one_shots, rot_loops) = map.take_rotator_sounds();
                for (path, pos) in rot_one_shots {
                    self.sfx.play_at(&path, pos, 1.0);
                }
                for (path, pos) in rot_loops {
                    let (l, r) = self.sfx.spatial_gains(pos, 1000.0);
                    let gain = l.max(r);
                    if gain > 0.01 {
                        ambient_loops.push((path, gain, Some(pos)));
                    }
                }
                self.sfx.update_ambient_loops(&ambient_loops);
            } else if no_sound {
                self.sfx.update_ambient_loops(&[]);
            }
        }

        if self.cg_show_events && !events_slice.is_empty() {
            self.push_console_line(format!("cg_ShowEvents: {} event(s)", events_slice.len()));
        }
        for msg in console_messages {
            self.push_console_line(msg);
        }
    }
}

/// Recording audio sink for headless tests verifying event-to-audio counts.
#[cfg(test)]
#[derive(Default)]
pub(super) struct RecordingAudioSink {
    pub sounds: Vec<String>,
    pub weapon_fire_sounds: usize,
    pub stop_door_calls: usize,
}

#[cfg(test)]
impl RecordingAudioSink {
    fn record(&mut self, rel: &str) {
        if rel.starts_with("weapon/")
            && !rel.contains("ricochet")
            && !rel.contains("brass")
            && !rel.contains("noammo")
            && !rel.contains("change")
            && !rel.contains("expl")
            && !rel.contains("Hgrenb")
            && !rel.contains("reload")
            && !rel.contains("start_")
            && !rel.contains("stop")
            && !rel.contains("fly")
            && !rel.contains("w_pickup")
        {
            self.weapon_fire_sounds += 1;
        }
        self.sounds.push(rel.to_string());
    }
}

#[cfg(test)]
impl GameplayAudioSink for RecordingAudioSink {
    fn play(&mut self, rel: &str) { self.record(rel); }
    fn play_variant(&mut self, paths: &[&str]) {
        if let Some(first) = paths.first() { self.record(first); }
    }
    fn play_variant_with_gain(&mut self, paths: &[&str], _gain: f32) {
        if let Some(first) = paths.first() { self.record(first); }
    }
    fn play_variant_at(&mut self, paths: &[&str], _pos: [f32; 3], _gain: f32) {
        if let Some(first) = paths.first() { self.record(first); }
    }
    fn play_at(&mut self, rel: &str, _pos: [f32; 3], _gain: f32) { self.record(rel); }
    fn play_with_gain(&mut self, rel: &str, _gain: f32) { self.record(rel); }
    fn play_player_model_sound(&mut self, _model: &[u8], filename: &str, _gain: f32) {
        self.record(filename);
    }
    fn play_player_model_sound_panned(
        &mut self,
        _model: &[u8],
        filename: &str,
        _gain: f32,
        _pan: Option<(f32, f32)>,
    ) {
        self.record(filename);
    }
    fn play_bot_voice_at(&mut self, _bot_id: u32, _model: &[u8], voice: BotVoice, _pos: [f32; 3]) {
        self.record(&format!("bot_voice:{voice:?}"));
    }
    fn spatial_gains(&self, _pos: [f32; 3], _clip_dist: f32) -> (f32, f32) { (1.0, 1.0) }
    fn stop_door_loop(&mut self) { self.stop_door_calls += 1; }
    fn update_door_sounds(&mut self, _sounds: crate::frontend::map_view::DoorSounds) {}
}
