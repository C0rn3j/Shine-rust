# Demo Recording Implementation

Investigation and implementation plan for full `.sdm` demo recording in
`ShineNative`. See [Demos in ShineNative](DEMOS.md) for playback/CLI usage and
[SDM file format](file-formats/SDM.md) for the wire format specification.

## Current State

A minimal camera-only prototype already exists:

- **Recorder (`DemoRecorder`)** in [`src/engine/demo.rs`](../src/engine/demo.rs):
  writes the 4-byte `0xffffffff` header, a minimal `GameContext` (`0x06`),
  per-frame `Snapshot` (`0x1a`) packets with a zeroed 10-byte transport header
  and trailing `0x00000000` poll boundary, and a 1-byte `0x02` stop record on
  `finish()`.
- **Console commands** in
  [`src/frontend/sdl3_window/console.rs`](../src/frontend/sdl3_window/console.rs):
  `record <demoname> [map]` and `stop`.
- **Recording HUD** in
  [`src/frontend/sdl3_window/render.rs`](../src/frontend/sdl3_window/render.rs):
  draws `DemoRec` / `DemoSize` overlay using file metadata size.
- **Cleanup & demo list refresh** in
  [`src/frontend/sdl3_window/mod.rs`](../src/frontend/sdl3_window/mod.rs):
  finishes active recording on map exit / window drop and rescans `Data/Demos/`.
- **Test coverage**: `demo_recorder_roundtrips_through_demo_player` in
  [`src/engine/demo.rs`](../src/engine/demo.rs).

### What Is Missing Today

- Only `origin`, `view_angles`, and `view_height` are written per snapshot.
- `GameContext` writes empty model, sound, effect, variable, and fog tables
  with hardcoded `max_clients = 1`, `game_type = 0`, `game_mode = 0`.
- Snapshots omit `stats`, `persistent`, `ammo`, `powerups`, all world objects
  (`ObjectState`), baselines, delta compression, and PVS/area bytes.
- No server events are recorded (sounds, impacts, weapon fire, player info,
  scores, teams, text, center prints, match flags).
- Capture runs once per rendered frame in `render.rs` using wall-clock
  `Instant::elapsed()`, rather than on a fixed simulation tick driven by
  match time.

---

## Original Engine Behavior (`ShineEng.dll`)

From Ghidra decompilation of `ShineEng.dll`:

| Function | Address | Behavior |
|---|---|---|
| `ClientRecordDemoCommand` | `0x1001b2b0` | Handles `record <demoname> <map> [fps]`. Opens `Data/Demos/<demoname>.sdm`, writes 4-byte `0xffffffff` header, sets recording flag, runs `lev <map>`. |
| `ClientRecordClientDemoCommand` | `0x1001b520` | Handles `recordclient <demoname> <server_addr> [fps]` for multiplayer client recording. |
| `ClientReceiveNetworkOrDemoMessage` | `0x1001b090` | When recording, copies each received network message (`10`-byte transport header + payload) into `g_sNet_recv_message` and calls `ClientWriteDemoMessage`. |
| `ClientWriteDemoMessage` | `0x1001b020` | Writes `[u32 le_len][payload]` and flushes. Empty polls write `0u32` (`DemoRecord::Empty`). |
| `ClientStopDemoRecording` | `0x1001b220` | Writes a 1-byte record containing opcode `0x02` (no 10-byte transport header) and closes the file. |

Because `ShineNative` runs a direct local simulation (`ActiveGameSession` +
`MapView`) instead of a client/server packet loop, full native recording must
**serialize live simulation state into the version 7.00 server command stream**
consumed by `ServerMessageDecoder` and (ideally) original `Shine.exe`.

---

## Required Work

### 1. Fix `BitWriter` String Alignment (Prerequisite)

- `BitReader::read_string` in [`src/engine/demo.rs`](../src/engine/demo.rs)
  skips the partial byte **plus one additional byte** when `bit % 8 != 0`,
  matching the original engine's byte pointer advancement:
  ```rust
  let start = self.bit.div_ceil(8) + usize::from(self.bit % 8 != 0);
  ```
- `BitWriter::put_string` currently only pads to the next byte boundary
  (`8 - (self.bits % 8)`). Any string written after a non-byte-aligned field
  (e.g., after a `Snapshot` or `PositionalSound`) will misalign playback in
  both `DemoPlayer` and the original game.
- **Action:** Match `BitReader::read_string` by emitting the extra zero pad
  byte when `self.bits % 8 != 0` (or guarantee byte alignment before opcodes
  that contain strings), and add a unit test covering unaligned writes.

### 2. Full `GameContext` (`0x06`) & Precaching Tables

Replace the empty placeholder context in `DemoRecorder::create` with live map
and session metadata:

- **Match header:** `version = 7.0`, `reset_mode`, `max_clients`, `game_type`,
  `game_mode`, `level_description`.
- **Model table (`models` + dynamic `0x1c` `ModelName`):**
  - Map `.slv` file, inline brush models (`*1`, `*2`, …), player/bot `.smd`
    models, weapon/pickup/projectile models.
  - Indices must match `ModIndex` (field `40`) and `ModIndex2` (field `41`).
- **Sound table (`sounds` + dynamic `0x1d` `SoundName`):**
  - Slot `0` is cleared by the original client after precaching; assign
    positive indices for `PositionalSound` (`0x0b`).
- **Effect table (`effects`):**
  - `(name, id)` pairs so `DemoPlayer::has_effect_table()` enables sprays and
    particle effectors (`eCLOBType == 9`).
- **Variables & fog:** key/value server variables, `fog_mode`, `fog_color`,
  `fog_density_or_distance`.

### 3. Full `PlayerState` Encoding in `Snapshot` (`0x1a`)

Match `player_state::WIDTHS` (52 fields) and the 4 masked arrays in
[`src/engine/demo/player_state.rs`](../src/engine/demo/player_state.rs):

- **Fields:**
  - `1`: move type (`3 = PM_DEAD` for death state).
  - `5`: `client_entity_index`.
  - `6..=8`: `origin` (compressed 13-bit signed int in `[-4096, 4095]` when
    exact integer, else raw `f32`).
  - `22`: `external_event` (10-bit token including repeat bits; `72` = weapon
    fire).
  - `24..=26`: `view_angles`.
  - `27`: `view_height` (8-bit unsigned wire encoding, no sign extension).
- **Masked arrays:**
  - `stats[16]`: `[0]` health, `[2]` active weapon item index, `[4]` armor,
    `[7]` owned weapons bitmask.
  - `ammo[16]`: indexed by weapon ammo tag (`[3, 3, 0, 4, 5, 1, 2, 6, 2]`),
    not raw weapon slot.
  - `persistent[16]`: `[5]` respawn counter (checked by
    `impact::player_spawns`).
  - `powerups[16]`: signed `i32` seconds converted to `f32` on read.
- **Delta encoding:** Compare against the selected base snapshot's
  `PlayerState` (or all-zero for a full snapshot).

### 4. World Objects (`ObjectState`), Baselines (`0x11`) & Delta History

Replace the empty object terminator (`w.put(0, 10)`) with a full object delta
encoder matching `object_state::FIELDS` (54 fields) and `object_state::MASKS`
in [`src/engine/demo/object_state.rs`](../src/engine/demo/object_state.rs):

- **Delta encoder:**
  - Support removal bit (`1`), unchanged bit (`0`), indexed 5-bit mask selector
    (`0..=30`), and explicit 54-bit mask (`selector = 31`).
  - Emit objects strictly in ascending order by 10-bit object number
    (`1..=1023`), followed by the `0` terminator.
- **Baselines (`0x11`) & 32-slot snapshot history:**
  - Store the last 32 emitted snapshots so each snapshot can delta against a
    prior sequence (`distance` `1..=31`), keeping packets well under
    `MAX_MESSAGE = 0x2000`.
- **Tracked entity types:**
  - **Players / bots (`eCLOBType = 2`):** origin, angles, `model_index`,
    `weapon`, `spawn_count`, `render_fx` (`0x20000` dead), `eEvent` (`72` for
    weapon fire with repeat bits).
  - **Moving inline brushes (`eCLOBType = 8`, `*N` models):** position and
    angle trajectories (`tPos`/`tAngles`: `trType = 4` linear start/duration/
    velocity for doors & lifts, or sampled angles for continuous rotators).
  - **Pickups, projectiles & sprays (`eCLOBType = 9`):** `effector_index`
    (field `29`), `RF_NODRAW` (`0x80000`), `loop_sound_index` (field `30`).
  - **Temporary impact / event objects (`eCLOBType > 32`):** bullet
    (`33`/`39`), grenade (`34`), rocket (`35`), blaster (`40`), blood/oil
    splatters/flows/gibs (`44`–`47`, `88`–`89`), sonic burst/cloud
    (`0x49`/`0x52`), player spawn (`69`), with normal direction quantized to
    the 162-direction table in
    [`src/engine/demo/impact.rs`](../src/engine/demo/impact.rs) and incident
    origin stored in fields `22..=24`.
- **Areas / PVS:** emit real areaportal visibility bytes (currently
  `area_count = 0`, max `63`).

### 5. Non-Snapshot Server Commands (Event Queue)

Add a lightweight per-tick event buffer drained into the demo message before
writing each `Snapshot`:

| Opcode | Event | Notes |
|---|---|---|
| `0x04` | `Text` | Channel, level, null-terminated text (chat, deaths, console lines). |
| `0x08` | `PlayerName` | Slot index + player/bot name (empty / `unconnected` removes row). |
| `0x09` | `PlayerTime` | Slot index + join time (`f32`). |
| `0x0a` | `PlayerScore` | Client ID, slot index, score (`i16`), ping (`f32`). |
| `0x0b` | `PositionalSound` | Flags, sound table index, optional entity & fixed-point vectors. |
| `0x0c` | `SoundControl` | Stop / modify looping sound. |
| `0x0d` | `NamedSound` | Direct sound path + optional volume byte. |
| `0x0f` | `PlayerTeam` | Slot index, team byte, client ID. |
| `0x14` / `0x15` | `CenterPrint` | Text with optional explicit duration (`0x15`). |
| `0x16` | `MissionResult` | Text + match flags (`i16`). |
| `0x12` / `0x13` | `Pause` / `Signon` | Lifecycle / pause state. |
| `0x18` / `0x19` | Fragmentation | Split payloads if a single message exceeds `MAX_MESSAGE`. |

### 6. Fixed-Tick Capture Cadence & Event Token Tracking

- Move snapshot capture out of `render.rs` (currently once per rendered frame
  with wall-clock `rec_start.elapsed()`).
- Record on a **fixed simulation tick** (20 Hz / `0.05s` default to align with
  `DemoPlayer::advance_timedemo`), stamped with match simulation time
  (`sess.match_elapsed`).
- Track persistent event sequence/repeat bits (bits `8..9` of `external_event`
  and `eEvent`, plus `spawn_count`) so deltas emit consecutive identical events
  (such as rapid weapon fire) once each without dropping or double-firing.
- Emit a sequence-0 bootstrap snapshot on recording start if needed to mirror
  original recordings (`enter-sp-2bots.sdm`).

### 7. Optional / Lower Priority

- Optional `[fps]` override argument on `record` (matching `0x1001b2b0`).
- `recordclient <demoname> <server_addr> [fps]` (only relevant once live
  multiplayer client networking is wired up).
- Compatibility testing of ShineNative-recorded `.sdm` files in the original
  `Shine.exe` (especially verifying `0x02` stop-record handling, since
  `ClientStopDemoRecording` writes no 10-byte transport header).

---

## Suggested Implementation Order

1. **Wire encoder basics:** fix `BitWriter::put_string` alignment; implement
   `encode_player_delta` and `encode_object_delta` with roundtrip unit tests
   against the existing decoders.
2. **Full `GameContext`:** populate models, sounds, effects, match metadata,
   variables, and fog from `ActiveMap` and `ActiveGameSession`.
3. **Fixed-tick recorder + full `PlayerState`:** capture at 20 Hz using
   simulation time; populate health, armor, weapon, ammo, powerups, death
   state, and fire event tokens.
4. **Entities & delta compression:** assign stable object IDs `1..=1023` for
   bots, inline brushes, pickups, projectiles, sprays, and temp impact events;
   add baselines (`0x11`) and the 32-snapshot history ring buffer.
5. **Event sink:** emit sounds (`0x0b`/`0x0d`), scoreboard updates
   (`0x08`/`0x09`/`0x0a`/`0x0f`), match flags (`0x16`), `Text` (`0x04`), and
   `CenterPrint` (`0x14`/`0x15`).
6. **Verification:** inspect generated `.sdm` files with
   `ShineNative --inspect-demo <file.sdm>`, replay in both `play` and
   `timedemo`, and verify in original `Shine.exe`.
