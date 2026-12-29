# Headless simulation: handoff

Temporary handoff for [HEADLESS-SIMULATION.md](HEADLESS-SIMULATION.md) Sections 1–2.
Fold anything still useful into that doc, then delete this file. (AGENTS.md
discourages `*-HANDOFF.md` files.)

## State at handoff

Committed as work in progress. **The full verification matrix was not run.**
The last targeted run (`cargo test --lib -- engine::sim frontend::sdl3_window::player_loop frontend::sdl3_window::session`)
compiled and passed 28 tests. 2 failed and 4 are ignored (the ignored ones were already ignored before this work).

### Done

- `src/engine/sim/` (portable, no SDL/GL/audio):
  - `command.rs`: `CommandButtons`, `WeaponSelect`, `PlayerCommand` (seq, axes,
    aim, held and pressed buttons, weapon select, `wish_xy()`), and
    `PlayerInputAccumulator`, which latches taps so they survive zero-tick
    frames and fire once across multi-tick frames. The 5 unit tests pass.
  - `events.rs`: the `GameplayEvent` enum and its supporting enums.
- `Sdl3Window` (`mod.rs`, `input.rs`, `render.rs`, `chat.rs`, `map_demo.rs`):
  - Adds an `input_accumulator` field, cleared wherever `keys_held` is cleared.
  - The 1–9 keys, `h` and the mouse wheel now queue commands instead of
    changing the session directly.
  - The new `sample_local_command(dt)` keeps arrow-key turning on the client.
  - Console `weapon` / `weapnext` / `medipack` commands still change the session
    directly, on purpose.
- `player_loop.rs`:
  - `step_gameplay(map, sess, &PlayerCommand, dt, GameplayStepConfig) -> Vec<GameplayEvent>`
    does not read `Sdl3Window`, `SfxPlayer` or `Instant`.
  - `bot_events.rs`, `combat_weapons.rs` and `projectiles_explosions.rs` now
    emit events instead of playing sounds or effects.
  - `begin_player_death` and `trigger_empty_weapon_switch` are now pure. The
    console `kill` command was updated to match.
- `player_loop/presentation.rs`:
  - The `GameplayAudioSink` trait has two implementations: `SfxPlayer` and
    `RecordingAudioSink` (test only).
  - `apply_presentation_timers` runs once per frame.
  - `consume_presentation_events` handles audio, particles, decals, springs and
    the HUD feed.
  - `Sdl3Window::consume_gameplay_events` handles camera snaps, the listener and
    ambient sounds, and death console lines.
- `ActiveGameSession.spread_rng`: hitscan spread is deterministic and no longer
  uses wall-clock nanoseconds.
- Removed the now-unused `play_*_sound` helpers from `session/gameplay.rs`.
- `enter_released_strafe_tap_does_not_accelerate_on_landing` is `#[ignore]`d:
  - OG `PlayerWalkMoveCandidate` (`0x10121200`) overbounces on landing at
    20, 60 and 120 Hz alike.
  - This matches `og-{20,60,120}.actor.csv.gz` Case 3, where `vy` goes from
    -320 to -438.63.
  - The cause is that the 0.75s jump arc is a whole number of ticks at each rate.
  - [HEADLESS-SIMULATION.md](HEADLESS-SIMULATION.md) has the frame-order trace
    and this finding under *Baseline notes*.
- Headless tests are in `player_loop/tests.rs`, which loads `Enter` without
  textures. Passing:
  - movement / walk / jump / land
  - pickup
  - death and respawn (`DeathCamera` needs `elapsed > 2.0` strictly)
  - one shot across a multi-tick frame (Rifle, slot 4; Pistol has
    `ammo_per_shot: 0`)

### Failing / next steps

1. Two tests fail: `baseline_fixture_firing_and_bot_kill_scores_frag` and
   `gameplay_consequences_apply_when_events_are_dropped`.
   - The rifle fires (ammo drops to 49), but the bot at `[-160,160,4]` keeps
     10 HP.
   - `camera_axes(yaw=0)` gives forward `[0,1,0]`, so the aim is correct.
   - Likely causes:
     - The eye height (`feet+PLAYER_EYE_HEIGHT`) passes over the bot's hitbox.
     - The bot is inside a wall or the world at that spot.
     - `spawn_bot_previews` moved the bot after placement.
     - The bot needs `aim_pitch_deg` slightly down.
   - Next: check `apply_hitscan_ray_weapon`'s result (`hit_actor`) and the bot's
     bounds.
2. Run the rest of the matrix, none of which has been run yet:
   - `cargo test --test native_launch`
   - `cargo build --release --bin ShineNative`
   - `python3 scripts/compare-physics.py --map enter --scenarios tests/physics/enter-player.txt --reference tests/physics/enter-player-reference --out /tmp/epc` (expect 18/18 PASS)
   - `bash scripts/build-web.sh` (emcc is at `/usr/lib/emscripten`)
   - The full `cargo test --lib`
3. Before this work, the full `cargo test --lib` already had 3 failures:
   - `packed_light_255_uses_ties_to_even_clamp_and_non_negative_dot`
   - `enter_and_refinery_spark_client_effects_parse_and_step`
   - `live_player_movement_collides_with_living_bot_but_not_dead_bot`
4. Smoke-test live play for these regressions:
   - weapon switch keys and wheel
   - medipack `h`
   - briefing dismiss
   - respawn click
   - teleport camera snap
   - landing view dip
   - shell casings and brass sound
   - pain sound cooldown
5. Things to watch for:
   - Presentation timers now decay once per frame, outside the sim. Before,
     they decayed per call inside the movement step. The values should be the
     same because the call was once per frame.
   - `step_sound_cooldown` and `pain_sound_cooldown` moved to presentation.
   - The ladder footstep cooldown is now gated in presentation.
6. Then start Section 3 of [HEADLESS-SIMULATION.md](HEADLESS-SIMULATION.md):
   split `ActiveGameSession` into player, match and presentation state.
