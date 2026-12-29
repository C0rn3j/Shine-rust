# Headless gameplay simulation checklist

Goal: run the same match logic in singleplayer, a listen server and a dedicated
server. The first milestone is two players completing a deathmatch in one
process without SDL3, OpenGL, audio or sockets. See the [networking proposal](NATIVE-NETWORKING.md)
for transport and deployment work.

Work in small changes. Keep the existing client playable after each step.
Record the test or replay that verifies each completed item.

## 1. Capture current behavior

- [x] Trace one frame from [render.rs](../src/frontend/sdl3_window/render.rs)
  through [player_loop.rs](../src/frontend/sdl3_window/player_loop.rs). Record
  the order of movement, world updates, firing, damage, bot decisions and scoring.
  *(See [Baseline notes](#baseline-notes) below.)*
- [x] Capture short input sequences and expected positions, velocities, ammo,
  health and scores for movement, firing, pickups, death and respawn.
  *(Verified by `player_loop::tests::baseline_fixture_*`.)*
- [x] Recheck `enter_released_strafe_tap_does_not_accelerate_on_landing` at
  20 Hz. Resolve or document the baseline failure before changing timing.
  *(Verified against OG `PlayerWalkMoveCandidate` `0x10121200` and `og-20.actor.csv.gz`;
  see [Baseline notes](#baseline-notes) below.)*

## 2. Separate input and presentation

- [x] Convert SDL key, mouse and binding state into per-player commands with
  a sequence number, movement axes, aim, held buttons, button presses and
  weapon selection. Test a short tap across zero and multiple ticks per frame.
  *(Implemented in `src/engine/sim/command.rs` and `Sdl3Window::sample_local_command`;
  verified by `engine::sim::command::tests::*`.)*
- [x] Make the gameplay step accept commands without reading `Sdl3Window`.
  Keep key bindings, sensitivity, camera smoothing and UI focus in the client.
  *(Implemented as `player_loop::step_gameplay` taking `PlayerCommand` and
  `GameplayStepConfig`.)*
- [x] Return gameplay events for shots, hits, explosions, pickups, deaths and
  score changes. Apply gameplay consequences even when no client consumes events.
  *(Defined in `src/engine/sim/events.rs`; verified by
  `player_loop::tests::gameplay_consequences_apply_when_events_are_dropped`.)*
- [x] Move sound, particles, camera kick and HUD feedback to event consumers.
  Verify that one shot produces one effect even when a frame spans several ticks.
  *(Implemented in `player_loop::presentation`; verified by
  `player_loop::tests::single_shot_across_multi_tick_frame_produces_one_effect`.
  Presentation timers, `step_sound_cooldown`, `pain_sound_cooldown`, and ladder
  footstep cooldown now live in presentation and decay once per frame.)*

## 3. Give the match ownership of gameplay

- [x] Split [ActiveGameSession](../src/frontend/sdl3_window/session/gameplay.rs)
  into per-player state, shared match state and local presentation state.
  Keep health, inventory, cooldowns and movement on each player; keep time,
  rules, projectiles and team scores on the match.
  *(Implemented as `PlayerState`, `MatchState` in `src/frontend/match_sim/state.rs`,
  and `LocalPresentationState` in `session/gameplay.rs`; presentation takes
  immutable `&MatchState`.)*
- [x] Give players and dynamic entities stable IDs. Test that a stale projectile
  owner or delayed event cannot refer to a new player reusing a vacant slot.
  *(Implemented in `src/engine/sim/ids.rs` (`PlayerId`, `EntityId`, `ActorId`,
  `PlayerSlots`, `EntityIdAllocator`); verified by
  `engine::sim::ids::tests::*` and
  `match_sim::tests::stale_player_id_projectile_and_delayed_event_do_not_affect_slot_reuse`.)*
- [x] Replace local-player-versus-bots assumptions in damage, telefrags,
  targeting, scoring and win conditions. Test two humans and a bot, including
  a match with no local player.
  *(Multi-player hooks added to `map_view` and `sim_bots` (`step_bots_multi`,
  `step_brush_frame_multi`, `step_rotators_multi`, `step_pickups_multi`,
  `apply_hitscan_ray_weapon_multi`, `actor_contact_multi`, `sonic_actor_hit_multi`,
  `step_domination_multi`) plus `MatchState::evaluate_match_result`; verified by
  `match_sim::tests::two_humans_and_a_bot_combat_telefrag_contested_pickup_and_frag_limit`
  and `match_sim::tests::zero_human_match_runs_bots_and_finishes_cleanly`.)*
- [x] Extract weapon and projectile rules from [player_loop/](../src/frontend/sdl3_window/player_loop/).
  Process each player's commands once and advance the shared world once per tick.
  *(Extracted into `src/frontend/match_sim/{state,weapons,combat,projectiles,step}.rs`
  with zero `sdl3_window`/SDL3/OpenGL/audio imports; `player_loop.rs` is now a
  thin adapter calling `match_sim::step_match`.)*
- [x] Separate gameplay randomness from cosmetic randomness. Record seeds for
  repeatable tests and verify that disabling effects leaves outcomes unchanged.
  *(Implemented `SimRng` in `src/engine/sim/rng.rs` stored on
  `MatchState::gameplay_rng` for spread and `select_player_respawn_with_rng`;
  verified by `match_sim::tests::gameplay_rng_isolated_from_cosmetic_rng_and_presentation`.)*

## 4. Load and step a world without the frontend

- [x] Split [map loading](../src/frontend/map_view/loader.rs) into gameplay data
  and client resources. Retain collision, material flags, entities, spawns,
  triggers and navigation data. Test loading `enter` without GPU uploads.
  *(Implemented `MapWorld`, `build_map_world`, `load_headless_map`, and
  `load_headless_map_with_layers` in `src/frontend/map_view/world.rs`;
  `LoadedMap` embeds `pub world: MapWorld` via `Deref`/`DerefMut`. Verified by
  `match_sim::tests::headless_map_load_retains_gameplay_data_without_gpu_uploads`.)*
- [x] Extract [world simulation](../src/frontend/map_view/sim/) and
  [bot logic](../src/frontend/map_view/sim_bots.rs) from `MapView`. Check movers,
  pickups, projectiles and bot decisions with rendering disabled.
  *(Moved `sim/{combat,corpses,physics_pickups,rotators,spawns,world_movers}.rs`,
  `sim_bots/`, `projectile*.rs`, `deviation.rs`, `sonic.rs`, and `match_sim/`
  onto `MapWorld` with visual side-effects deferred to `LoadedMap::flush_world_visual_events()`.
  Verified by `match_sim::tests::headless_world_steps_movers_pickups_projectiles_and_bots_without_renderer`
  and `match_sim::tests::gameplay_rng_isolated_from_cosmetic_rng_and_presentation`.)*
- [x] Give the match a fixed tick and an explicit update order. Compare candidate
  rates against the movement fixtures before choosing a default. Define how to
  handle slow frames and bound catch-up work.
  *(Added `MatchClock` in `src/engine/sim/clock.rs` (`DEFAULT_TICK_HZ = 60`,
  `DEFAULT_MAX_FRAME_DT = 0.1s`, `DEFAULT_MAX_TICKS_PER_FRAME = 4`) and
  `step_match_frame` with an explicit 9-phase update order documented in
  `src/frontend/match_sim/step.rs`. Verified by `engine::sim::clock::tests::*`
  and `match_sim::tests::candidate_tick_rates_stay_within_movement_tolerance`.)*
- [x] Run the same tick-indexed commands at different render rates and without
  rendering. Compare discrete outcomes exactly and document movement tolerances.
  *(Verified by `match_sim::tests::fixed_tick_commands_match_across_render_rates_and_headless`
  across headless direct ticks, 30 FPS, 60 FPS, 144 FPS, and jittery frame deltas:
  exact equality on `match_elapsed`, `feet_pos`, `velocity`, `health`, `ammo`,
  `frags`, bot health, and `gameplay_rng.seed()`.)*
- [x] Test that opening the host console or showing a death camera cannot pause
  other players, world updates or match timers. Make offline pause explicit.
  *(Added `MatchState::offline_paused` synced from `pause_menu_open` in `render.rs`;
  `update_player_movement` keeps stepping with a neutral local command while
  `console_open` is true. Verified by
  `match_sim::tests::console_and_death_camera_do_not_pause_world_or_other_players_while_offline_pause_does`.)*

## 5. Prove the shared runner works

- [x] Isolate frontend dependencies through a separate crate or Cargo features.
  Check [lib.rs](../src/lib.rs) and register `ShineServer` explicitly in
  [Cargo.toml](../Cargo.toml) (`autobins = false`). Document the build command.
  *(Added `[features] default = ["frontend"]; frontend = []` in `Cargo.toml`,
  marked `Shine`/`ShineNative`/`ShineWeb` with `required-features = ["frontend"]`,
  registered `ShineServer` at `src/bin/shine_server.rs`, gated `gl_backend`,
  `sdl3_window`, and GL/render-only `map_view` modules behind
  `#[cfg(feature = "frontend")]`, and moved pure-CPU timing/entity parsers to
  `weapon_rules.rs` and `loader_entities.rs`. Build command:
  `cargo build --release --no-default-features --bin ShineServer`.)*
- [x] Build and run the server with staged game data on a machine without SDL3,
  OpenGL, display or audio services. Check linked libraries and runtime loading.
  *(Built `target/release/ShineServer` with `--no-default-features`; `ldd` lists
  only `linux-vdso.so.1`, `libgcc_s.so.1`, `libm.so.6`, `libc.so.6`, and
  `ld-linux-x86-64.so.2`; `strings` confirms zero `libSDL3`/`libGL`/`libOpenGL`/
  `SDL_Init`/`glBindTexture` references. Verified under
  `env -i PATH=/usr/bin:/bin ./target/release/ShineServer --data ../NMG/HTT/Data --map enter --bots "LR300 t=2 s=1 n=BotA;Baster t=2 s=1 n=BotB" --ticks 240 --restart-count 1`
  — exit 0 with identical deterministic spawns across restarts.)*
- [x] Drive two independent command streams in memory. Assert movement, a
  contested pickup awarded once, a kill credited to the shooter, respawn,
  frag-limit victory and a clean restart with scores and projectiles reset.
  *(Added `MapWorld::reset_for_restart` and `MatchRunner` in
  `src/frontend/match_sim/runner.rs`; verified under both
  `--no-default-features` and default features by
  `match_sim::tests::match_runner_two_independent_streams_full_lifecycle_and_clean_restart`.)*
- [x] Route singleplayer through the same runner. Repeat the fixtures from
  section 1 and verify bot matches, team scoring, demo capture and playback.
  *(`Sdl3Window::update_player_movement` now delegates directly to
  `match_sim::step_match_frame` using `sample_local_command_from_state`;
  verified by `player_loop::tests::singleplayer_baseline_fixtures_and_team_scoring_via_match_runner`,
  all `player_loop::tests::baseline_fixture_*`, `native_launch`, and
  `sdl3_window::view_motion::*`.)*
- [x] Run relevant Rust tests, `cargo build --release --bin ShineNative` and
  `bash scripts/build-web.sh`. Smoke-test native and browser gameplay.
  *(Verified: `cargo test --no-default-features --lib` 491/491 + `shinemap`
  149/149; targeted default `engine::sim`/`engine::demo`/`match_sim`/
  `sdl3_window` 178/178; `native_launch` 3/3; `compare-physics.py` 18/18;
  `./scripts/verify-ai.sh` exit 0 (`mean_dPos: 494.3u`, `lagMean: 301.5u`,
  `test-progress-report.py` 13/13); `ShineServer` release + `ldd` + `env -i`;
  `ShineNative` release; `bash scripts/build-web.sh` exit 0. Interactive
  display/browser GUI smoke testing remains manual when a display is attached.)*

## 6. Hand off to networking

- [x] Define what a client can observe at a tick: player and entity state,
  acknowledged input sequence and ordered gameplay events. Keep the wire
  representation independent of Rust session and renderer layouts.
  *(Implemented in `src/engine/sim/snapshot.rs` (`TickSnapshot`, `PlayerSnapshot`,
  `BotSnapshot`, `ProjectileSnapshot`, `PickupSnapshot`, `MoverSnapshot`,
  `SequencedEvent`, `WireEventKind`, `ClientInputMessage`, `NetMessage`) and
  versioned bounded little-endian codec `src/engine/sim/wire.rs`
  (`encode_message`, `decode_message`, `PROTOCOL_VERSION = 1`). Verified by
  `engine::sim::wire::tests::*`.)*
- [x] Test a late join and correction using an in-memory snapshot plus subsequent
  commands. Ensure replay cannot duplicate damage, sounds or pickup awards.
  *(Implemented `ServerHost` and `ClientReplica` in
  `src/frontend/match_sim/net_session.rs` with spectator support,
  epoch-versioned restart, immutable `&MapWorld` kinematic prediction +
  reconciliation, and monotonic `event_seq` deduplication. Verified by
  `match_sim::net_session::tests::net_session_late_join_spectator_reconciliation_and_no_duplicate_effects`.)*
- [x] Exercise dropped, delayed, duplicated and reordered messages before
  relying on a particular transport. Keep native and browser adapters outside
  the simulation.
  *(Implemented `MessageTransport`, `FaultProfile`, `SimulatedChannel`, and
  `SimulatedNetwork` in `src/engine/sim/transport.rs`; verified by
  `engine::sim::transport::tests::*` and
  `match_sim::net_session::tests::net_session_survives_dropped_delayed_duplicated_and_reordered_messages`.)*

## Baseline notes

### Frame execution order

Observed in [render.rs](../src/frontend/sdl3_window/render.rs) and
[player_loop.rs](../src/frontend/sdl3_window/player_loop.rs) (with
`bot_events.rs`, `combat_weapons.rs`, and `projectiles_explosions.rs`):

1. `Sdl3Window::clear_and_swap`: computes frame `dt` (clamped to `0.1s`), updates
   menu background, announcement timer, smoothed FPS, and rotator time, then
   calls `update_player_movement(dt)` unless demo playback, pause menu, or a
   finished match is active.
2. `Sdl3Window::update_player_movement(dt)`: returns early if no map is loaded
   or `console_open` (pausing gameplay); otherwise runs `step_player_and_bots(dt)`:
   1. Arrow-key turning & sprint flag; early-exit branches for briefing
      free-fly/dismiss, noclip free-fly, or death-camera countdown/respawn
      (including corpse spawn and respawn telefrags).
   2. Movement wish vector & `respawn_input_locked` clear.
   3. World movers: `step_brush_frame` (doors/lifts + crush), `step_rotators`
      (rotators + corpses + gravity controls), `step_breakables`,
      `step_surface_flares`.
   4. Player physics: `step_flying_player` or `step_player_timed`, jump cue /
      tactical leg jump reduction, landing fall-impact damage & death.
   5. Cooldowns, water immersion transitions, footsteps / `bob_cycle`,
      teleporters, jumppads, rotator/door crush damage.
   6. Bot AI (`step_bots_with_player_aim`), then
      `bot_events::process_bot_attacks_and_pickups` (bot projectiles, shots,
      spawns, killfeed, bot-to-player damage & death, tactical bleed, hurt
      triggers, liquid/drowning damage, thunder, `step_pickups_with_ammo`).
   7. `combat_weapons::step_combat_and_player_fire` (bot alive snapshot,
      cooldown/powerup timers, weapon switch/pending switch, continuous weapon
      release, fire animation events, attack start, shot attempts: ammo,
      projectiles, hitscan rays).
   8. `projectiles_explosions::step_projectiles_and_explosions` (entity slot
      allocation/sort, projectile flight/bounce/teleport/contact, explosions +
      splash/direct BSP/player damage, sonic clouds, `entity_slots.finish_frame`).
   9. Player frag crediting (alive-to-dead bot diff), CTF step, Team/CTF/DM
      score audio, impact TTL retain, camera/spring/spatial SFX/corpse/gib tail.
3. Post-`step_player_and_bots` in `update_player_movement`: advances
   `match_elapsed += dt`, `zoom.advance(dt)`, Domination capture/score step, and
   delayed lead audio (still executes on briefing/noclip/death-cam early returns).
4. Back in `clear_and_swap`: checks match win/time-limit conditions
   (`match_result` & mission unlock), updates continuous SFX loops, tactical
   head-damage view jitter, target-ID hint, demo recorder snapshot,
   `map.render(...)`, and HUD/menu overlays.

### `enter_released_strafe_tap_does_not_accelerate_on_landing` baseline (20/60/120 Hz)

- Verified against Ghidra (`PlayerWalkMoveCandidate` `0x10121200`,
  `PlayerApplyMovementFriction` `0x1011f9f0`) and
  `tests/physics/enter-player-reference/og-{20,60,120}.actor.csv.gz` (Case 3:
  `vy -320 -> -438.63` at 20 Hz tick 21, 60 Hz tick 61, and 120 Hz tick 121).
- Because the jump arc period (`2 * 300 / 800 = 0.75s`) is an exact integer
  multiple of `1/20s`, `1/60s`, and `1/120s`, the player lands inside the
  `0.25u` ground probe with `vz = -300` unclipped at **20 Hz (tick 15), 60 Hz
  (tick 45), and 120 Hz (tick 90)**. On the next tick, `PlayerWalkMoveCandidate`
  clips `[-2, 0, -300]` against `[0, 0, 1]` with `1.001` overbounce and
  rescales to 3D speed (`~300.007`), producing a horizontal burst across all
  three rates.
- Because this is authentic OG `ShineEng.dll` behavior required for 18/18
  `enter-player` parity, `physics_pickups.rs` is left unchanged. The reproducer
  test is marked `#[ignore]` with this rationale until Section 4 decides whether
  to keep exact OG parity or diverge from it.

### Section 1–2 implementation notes

- `DeathCamera::advance` requires strict `elapsed > 2.0` before accepting
  attack/force-respawn input (matching OG `ServerProcessClientMoveCommand`
  `0x1004d940`).
- Console `weapon`, `weapnext`, and `medipack` commands intentionally still
  mutate the session directly; live key bindings (`1`–`9`, `h`, mouse wheel)
  queue into `PlayerInputAccumulator`.
- `step_sound_cooldown`, `pain_sound_cooldown`, and presentation timers decay
  once per frame inside `apply_presentation_timers` rather than per simulation
  tick.
- Baseline fixture tests in `player_loop/tests.rs` load `Enter` headlessly
  (no textures), use Rifle (slot 4, since Pistol has `ammo_per_shot: 0`), and
  aim along the open `-Y` corridor (`yaw = 180°`) from `[-160, 64, 4.0125]`.

### Section 4 fixed-tick & rate comparison notes

- `compare-physics.py` passes **18/18** at all three candidate rates (`20 Hz`,
  `60 Hz`, `120 Hz`): max position drift vs OG `ShineEng.dll` is `0.00013u`
  (20 Hz), `0.00033u` (60 Hz), and `0.00032u` (120 Hz); mover drift is `0.00000u`.
- Default fixed tick is **60 Hz** (`DEFAULT_TICK_DT = 1.0 / 60.0`): smooth
  frame pacing for native/web without 120 Hz CPU overhead, and exact integer
  alignment with the `0.75s` jump arc period.
- Slow-frame policy (`MatchClock`): clamp incoming `frame_dt` to
  `[0.0, 0.1s]`, treat non-finite deltas as `0.0`, run at most `4` ticks per
  render frame, and drop excess full-tick backlog (`accumulator %= tick_dt`) so
  stalls never spiral.
- Across different **render rates** (30/60/144 FPS, jittery, headless) running
  the same tick-indexed commands, discrete and movement outcomes match **exactly**
  (`0.0` tolerance). Across different **simulation tick rates** (20/60/120 Hz),
  walk+jump+land on `Enter` stays within `< 2.0u` floor Z and `< 40.0u` horizontal
  travel relative to 60 Hz.
