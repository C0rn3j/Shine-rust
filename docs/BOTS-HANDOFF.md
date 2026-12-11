# Bot implementation handoff

## User objective

Implement single-player bots and their behavior **as in the original game**,
not just approximations or parser-only milestones. The user has repeatedly
asked to continue and finish the implementation. Original behavior is **not
complete**; do not describe the current bots as a faithful port. Continue
implementation, testing and runtime comparison rather than stopping at another
standalone scaffold.

Read `Agents.md` before working. The repository is `shine-rust/`; preserve the
game installation, original binaries, unrelated files, and the Ghidra project.
Use a separate staged copy for native execution. Commit between milestones.

## Current state

At commit `3a3ffaa`, `ShineNative` loads mission roster entries and bot logic
and renders/spawns bots. It has an **approximate** gameplay loop with patrol,
line-of-sight pursuit, hitscan bot combat, bot-versus-bot targeting, damage,
explosions, death/respawn, and player-style teleport, jump-pad and hazard
handling. Models remain in bind pose. Team targeting assumes the player is team
1; game modes and objectives are not faithfully implemented. Spawn selection,
combat, movement, trigger handling, and respawn event scheduling remain
approximate. In-game behavior/rendering have **not** been verified.

The original AI script records are parsed, **not interpreted**. The instruction
event router in `src/engine/bot_logic.rs` is a standalone exact-pair lookup
with a callback API; gameplay does not feed it events, resolve active
instructions, execute sentence callbacks, or implement native ordering or
lifetime. Do not confuse a matching record with a working original AI graph.

`BotMaps/*_rmp.map` reference-point neighbors are parsed and used for an
approximate patrol. Special traversal, original reference-map graph algorithms,
clusters, and goal selection are not implemented. Missing/invalid navigation
data falls back to patrol between map spawn points.

## Relevant files

- `src/engine/bot_logic.rs`: byte-preserving script entity parser, roster
  parser, navigation graph extraction, instruction subscriptions and
  standalone router, attack-button state helpers.
- `src/frontend/map_view.rs`: bot models, spawning, simulation, fallback
  navigation/combat, map triggers, death and respawn.
- `src/frontend/sdl3_window.rs`: mission parsing, selection and gameplay loop.
- `TODO_AI.md`: limitations and subsystem checklist.
- `progress/shineeng.json` and `progress/README.md`: evidence and tracking.
- `../NMG/HTT/Data/Scripts/SingleRules.scr`: shipped rosters.
- `../NMG/HTT/Data/Scripts/*.map`: bot instruction/objective/sentence records.
- `../NMG/HTT/Data/BotMaps/*_rmp.map`: reference points, links, clusters and
  special navigation data.
- `../Bin/ShineEng.dll`: selected executable baseline. The extracted
  installation's DLL may differ and must not be silently substituted.

## Original-engine findings

The canonical Ghidra project is `../Hired team trial gold.gpr`; connect to
project `Hired team trial gold`, explicitly target `/ShineEng.dll`, and verify
its executable path and SHA-256 before further analysis. Selected baseline
SHA-256: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
All findings below are **static**, not runtime observations.

- Single-player difficulty dispatch at `0x1002c9c4` uses the Hard roster for
  Impossible and sets `bot_damage_factor` to 1.5. Native applies this to its
  approximate damage; parity is not established.
- `0x10100050` loads `refpoint`, `refpointcluster` and `worldspawn` entities;
  `0x10109f90` clamps the neighbor count at point offset `0xfd` to 30 and
  resolves the IDs at `0x120` to pointers. Native safely rejects inconsistent
  records; it does not model all fixups. Shipped Enter has 551 points.
- Instruction setup `0x100e8c90` processes six type slots and 16-byte subtype
  slots with `0xff` sentinels. `0x100e8870` registers event types 1–40.
  `0x100e8bb0` invokes objective processing and prepares sentence work;
  delivery, ordering, ownership and lifecycle still need reconstruction.
- `AIRegister_S_Respawn` at `0x100c4570` registers callback
  `AICallback_S_Respawn` at `0x100c45b0` (defined and annotated in Ghidra).
  It conditionally deletes AI objects, resets queues through `0x100cd6b0`, and
  sets bit `0x1000` at AI-world offset `0x13f4`.
- `0x100f7860` maps that bit through `0x100f7ae0` into the attack button;
  `0x100f7d50` emits user-command button bit 0. `0x10116dc1` sets the
  death deadline to host time + 2.0 seconds; `ServerProcessClientMoveCommand`
  at `0x1004d940` requires current time strictly past that deadline and
  attack button bit 0, unless force-respawn applies. The native scaffold uses
  the button encoding and deadline but **assumes attack is held while dead**;
  it does not execute this AI event/callback chain. Spawn placement is also
  approximate.
- `FUN_10114790` at `0x10114790` selects the first available spawn class in
  order: `testplayerstart`, `info_player_deathmatch`, `info_player_start`,
  `player_start`, `info_player_team1`, `info_player_team2`.
  `FUN_101146c0` chooses randomly among candidates, with an optional occupancy
  check and first-candidate fallback. `CtfSelectTeamSpawnPoint` at `0x10006a80`
  has separate team-specific logic. These findings are not yet a full spawn
  port; inspect callers, occupancy, random state and actual mode selection.

Ghidra annotations were saved. `TODO_AI.md` and `progress/shineeng.json` record
the current evidence and explicit gaps; check them before changing claims.

## Next steps

1. Trace the original AI world's event creation, queueing and dispatch,
   instruction/objective activation and sentence instantiation. Resolve how
   script names link to registered native callbacks, including `I_Respawn` →
   `S_Respawn`. Model event timing, ordering, state and object lifetime rather
   than dispatching every matching template unconditionally.
2. Implement and test a vertical slice: actual dead-player event → active
   instruction → sentence callback → AI command/button → server deadline and
   spawn selection. Remove the held-attack fallback only when this complete
   slice works. Implement force-respawn and ordinary/team spawn behavior from
   evidence, not from assumptions.
3. Trace and port navigation goal selection, reference clusters, traversal,
   lifts, jumps, ladders and teleports; use objective-specific behavior.
   Implement original perception, target selection, weapons, team handling,
   items, animation and mission objectives incrementally.
4. Validate with focused unit and asset-backed tests, then compare against
   original gameplay using a staged installation. State clearly which behavior
   is static evidence, inference, or observed runtime behavior.

## Validation and workspace

Most recent validation at `3a3ffaa`: **251 library tests**, native launch test,
11 progress-report tests, Linux `ShineNative` release build, and Windows i686
`Shine` and x86_64 `ShineNative` release builds passed. These do not establish
in-game parity.

From `shine-rust/`:

```sh
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib
cargo test --test native_launch
python3 scripts/test-progress-report.py
cargo build --release --bin ShineNative
cargo build --release --bin Shine --target i686-pc-windows-gnu
cargo build --release --bin ShineNative --target x86_64-pc-windows-gnu
```

The repository has unrelated untracked captures and screenshots; leave them
untouched. Relevant prior milestones include `21489cd`, `6b38cec`, `e3b152d`,
`3e827ff`, `53ed8b4`, `2a86da3`, `4c3c380`, `0ad5204`, and `3a3ffaa`.
