# Headless gameplay simulation checklist

Goal: run the same match logic in singleplayer, a listen server and a dedicated
server. The first milestone is two players completing a deathmatch in one
process without SDL3, OpenGL, audio or sockets. See the [networking proposal](NATIVE-NETWORKING.md)
for transport and deployment work.

Work in small changes. Keep the existing client playable after each step.
Record the test or replay that verifies each completed item.

## 1. Capture current behavior

- [ ] Trace one frame from [render.rs](../src/frontend/sdl3_window/render.rs)
  through [player_loop.rs](../src/frontend/sdl3_window/player_loop.rs). Record
  the order of movement, world updates, firing, damage, bot decisions and scoring.
- [ ] Capture short input sequences and expected positions, velocities, ammo,
  health and scores for movement, firing, pickups, death and respawn.
- [ ] Recheck `enter_released_strafe_tap_does_not_accelerate_on_landing` at
  20 Hz. Resolve or document the baseline failure before changing timing.

## 2. Separate input and presentation

- [ ] Convert SDL key, mouse and binding state into per-player commands with
  a sequence number, movement axes, aim, held buttons, button presses and
  weapon selection. Test a short tap across zero and multiple ticks per frame.
- [ ] Make the gameplay step accept commands without reading `Sdl3Window`.
  Keep key bindings, sensitivity, camera smoothing and UI focus in the client.
- [ ] Return gameplay events for shots, hits, explosions, pickups, deaths and
  score changes. Apply gameplay consequences even when no client consumes events.
- [ ] Move sound, particles, camera kick and HUD feedback to event consumers.
  Verify that one shot produces one effect even when a frame spans several ticks.

## 3. Give the match ownership of gameplay

- [ ] Split [ActiveGameSession](../src/frontend/sdl3_window/session/gameplay.rs)
  into per-player state, shared match state and local presentation state.
  Keep health, inventory, cooldowns and movement on each player; keep time,
  rules, projectiles and team scores on the match.
- [ ] Give players and dynamic entities stable IDs. Test that a stale projectile
  owner or delayed event cannot refer to a new player reusing a vacant slot.
- [ ] Replace local-player-versus-bots assumptions in damage, telefrags,
  targeting, scoring and win conditions. Test two humans and a bot, including
  a match with no local player.
- [ ] Extract weapon and projectile rules from [player_loop/](../src/frontend/sdl3_window/player_loop/).
  Process each player's commands once and advance the shared world once per tick.
- [ ] Separate gameplay randomness from cosmetic randomness. Record seeds for
  repeatable tests and verify that disabling effects leaves outcomes unchanged.

## 4. Load and step a world without the frontend

- [ ] Split [map loading](../src/frontend/map_view/loader.rs) into gameplay data
  and client resources. Retain collision, material flags, entities, spawns,
  triggers and navigation data. Test loading `enter` without GPU uploads.
- [ ] Extract [world simulation](../src/frontend/map_view/sim/) and
  [bot logic](../src/frontend/map_view/sim_bots.rs) from `MapView`. Check movers,
  pickups, projectiles and bot decisions with rendering disabled.
- [ ] Give the match a fixed tick and an explicit update order. Compare candidate
  rates against the movement fixtures before choosing a default. Define how to
  handle slow frames and bound catch-up work.
- [ ] Run the same tick-indexed commands at different render rates and without
  rendering. Compare discrete outcomes exactly and document movement tolerances.
- [ ] Test that opening the host console or showing a death camera cannot pause
  other players, world updates or match timers. Make offline pause explicit.

## 5. Prove the shared runner works

- [ ] Isolate frontend dependencies through a separate crate or Cargo features.
  Check [lib.rs](../src/lib.rs) and register `ShineServer` explicitly in
  [Cargo.toml](../Cargo.toml) (`autobins = false`). Document the build command.
- [ ] Build and run the server with staged game data on a machine without SDL3,
  OpenGL, display or audio services. Check linked libraries and runtime loading.
- [ ] Drive two independent command streams in memory. Assert movement, a
  contested pickup awarded once, a kill credited to the shooter, respawn,
  frag-limit victory and a clean restart with scores and projectiles reset.
- [ ] Route singleplayer through the same runner. Repeat the fixtures from
  section 1 and verify bot matches, team scoring, demo capture and playback.
- [ ] Run relevant Rust tests, `cargo build --release --bin ShineNative` and
  `bash scripts/build-web.sh`. Smoke-test native and browser gameplay.

## 6. Hand off to networking

- [ ] Define what a client can observe at a tick: player and entity state,
  acknowledged input sequence and ordered gameplay events. Keep the wire
  representation independent of Rust session and renderer layouts.
- [ ] Test a late join and correction using an in-memory snapshot plus subsequent
  commands. Ensure replay cannot duplicate damage, sounds or pickup awards.
- [ ] Exercise dropped, delayed, duplicated and reordered messages before
  relying on a particular transport. Keep native and browser adapters outside
  the simulation.
