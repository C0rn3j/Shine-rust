# Savegame & Loadgame Reverse Engineering (`ShineEng.dll`)

Static findings verified against `Bin/ShineEng.dll`
(`SHA-256: 0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`).

## Console Commands

| Command | Address | Behavior |
|---|---|---|
| `save` / `load` | `0x100041f0` | Empty stubs (`SPI_jnmInit`) — do nothing in OG. |
| `savegame [s=<slot>] [u=<user>]` | `0x101442e0` | Requires active server (`g_nServer_active != 0`). If `s=` is omitted, cycles a 16-slot counter (`0..15`, `_DAT_10460af8`). Creates `<SavePath><user>/slot<slot>/` (deleting any existing contents recursively), then calls `CServer::ServerWriteSaveGameFiles` (`0x10058410`). |
| `loadgame [s=<slot>\|<slot>] [u=<user>]` | `0x101445b0` | Requires `g_nNetworkMode == 1` (singleplayer/local server) and at least one argument. Resolves `<SavePath><user>/slot<slot>/`, calls `CServer::ServerLoadSaveGameFiles` (`0x10058730`), and on active client issues `connect 127.0.0.1`. |

## Slot Directory Files

Each `slot<N>/` directory contains:

1. **`CSObjects.map`** — Text block list of serialized server entities.
   - The server skips absent and removed entities. `CEntity::ServerObjectWriteSaveRecord` (`0x1005c530`) passes the slot directory to vtable `+0x20`. A true result writes `{\n`, calls vtable `+0x5c`, and writes `}\n`.
   - Loaded by `CServer::ServerLoadSerializedObjects` (`0x10058c20`): parses key/value blocks (`ObjectType`, `ObjectSubType`), allocates via `ServerCreateAndLinkObjectByNameAndType`, applies fields, runs post-load vtable hooks `+0x70`, `+0x98`, and `+0x18`, and rebuilds the free entity list.
2. **`EventHeap.sve` + `Events.map`** — Written by `CWorldEventHeap::SaveEventHeapFile` (`0x100fb070`) / `SaveEventHeapMapFile` (`0x100fb260`):
   - `EventHeap.sve`: 4 integer lines (`nTotalAllocated`, `nMaxUsedIndex`, `nPoolCapacity`, `nFreeStackTop`).
   - `Events.map`: `{ ... }` block records for active event heap entries (`IdealEventRecord::WriteIdealMapHeaderFile`).
   - [Load](../decomp/src/ShineEng/world_events.cpp) (`0x100fb140`) reads the
     four counters and then resets the pool, clearing the high-water mark
     and stack position. `0x100fb330` uses the `Num` key to select a record
     for each block. `0x100fb440` counts records with a nonzero state byte
     and writes their indices starting at that count. This is the observed
     code path; successful restoration of a running game is untested.
   - The [writer and parser](../decomp/src/ShineEng/world_events.cpp)
     (`0x100fa070`, `0x100fa550`) skip descriptors with a nonzero `base`.
     The writer visits both `event_type` entries in the table at
     `0x10184c98`. The parser uses the first case-insensitive match and
     returns −1 for an unknown key. The block parser
     (`0x1011e5a0`) consumes both tokens for keys beginning with `_` but
     leaves those pairs out of the result.
3. **`CServer.sve`** — Versioned text metadata file (`version == 2`):
   - On version mismatch, `ServerLoadSaveGameFiles` closes the file and prints `"Savegame is version %i, not %i\n"`.
   - Sequential fields:
     1. Version integer (`2`)
     2. `sv_RuleProfile` string
     3. `sv_gametype` string
     4. `sv_ruletask` string
     5. `sv_ruletasknum` float formatted as `%.0f`
     6. Map name string (copied into `CServer::aMap_name`, max 63 bytes)
     7. `area_count` integer (must match loaded BSP `area_count` on load)
     8. `area_count * area_count` space-separated integers (`area_connections` matrix)
     9. `flMatch_time` float
     10. `g_flServer_game_time` float
     11. Light style count (one past the last nonempty entry, at most 256), followed by that many lines. The writer emits blank lines for gaps. The loader's `%s` skips whitespace, so gaps can shift subsequent reads.
     12. Waypoint node count. A nonzero value clears the bot graph, loads `<map>_rmp.map` into the server world's graph and records the restored game time.
     13. Zero or more `<cvar_name> <cvar_value>` lines for **every registered cvar with flag bit `0x1000` (`CVAR_SAVEGAME`)**.

The [save and load routines](../decomp/src/ShineEng/server_save.cpp) take
the directory resolved by the command handler. The loader spawns the map
before comparing area counts, restores the portal matrix and rebuilds
connectivity. It then destroys the map's initial objects before reading
`CSObjects.map`. The server load state moves from 1 to 2 around the object
parser, whose return value is ignored.

### Bot state

The [bot save routines](../decomp/src/ShineEng/ideal_save.cpp) write
`IObjects.map` first (`0x100e6450`). Both pools contribute live objects
whose `+0x20` virtual method succeeds. The writer encloses each object's
`+0x60` output in braces. `IdealAIWorld.sve` then stores the script name,
owner ID, four cached waypoint results, movement and search state, main
objective ID and counters. The bot's event heap uses the same directory.

The loader (`0x100e69c0`) initializes the session and restores the objects
before resolving the main objective. It clears out-of-range waypoint
references and reports an owner mismatch but continues loading. A missing
script name produces a blank line, which the loader's `%s` skips.

### Typed text fields

The [field writer](../decomp/src/ShineEng/typed_fields.cpp) (`0x10126a00`)
takes a file, an object base address and a field descriptor. For a vector
list, it finds the last row with any nonzero component and prints all
triples through that row, including intervening zero vectors. It omits
an entirely zero list. String lists likewise omit trailing nulls and
print `NULL` for missing entries before the last string.

### Diagnostic output

The [diagnostic routine](../decomp/src/ShineEng/server_dump.cpp)
(`0x100575b0`) writes `CServer.dump`, `AI_XData.classes` and `Classes.tree`.
It stops if creating `params` fails, including when that directory already
exists. On success it constructs temporary objects to print their field
descriptors, then writes `AI_Functs.list`.

`CServer.dump` prints the size of `CServer` as
`0x95150`, the same range cleared by `ClearGameMemory`. The double at
`+0x8fea0` (`lastchecktime`) gives the VC6 class eight-byte alignment;
the last sound index ends at `+0x9514c`. The light style pointers start
at `+0x8fee8`.

## `CVAR_SAVEGAME` (`0x1000`) Flag Parity

Static scan of `.data` found:
- **`RendOGL.dll`:** `0` of `131` cvars carry `0x1000`.
- **`ShineEng.dll`:** `63` of `332` cvars carry `0x1000` (all 63 are tagged in `src/engine/runtime/config_vars.rs`), plus the 4 explicit header cvars above (`SAVEGAME_EXPLICIT_CVARS`).

`ServerWriteSaveGameFiles` (`0x10058410`) is the only function in `ShineEng.dll` that tests `flags & 0x1000`. `CVAR_SAVEGAME = 0x1000` is recorded in both Ghidra's `/ghidra-mcp/ECvarFlags` enum (added in place) and `src/engine/runtime/config_vars.rs`.

## Runtime Verification Status

- `ShineNative` implements full native `save`/`savegame` and `load`/`loadgame` via `ShineNative.sav` (v1, `src/frontend/map_view/save_state.rs` + `src/engine/savegame.rs`), without requiring OG `Shine.exe` save compatibility. It saves and restores player state (including weapons, ammo, powerups, crouch, tactical bleed/organ damage, and death camera), lifts/doors/trains and rebuilt area-portal connectivity, rotating brushes (e.g. the `enter` fan), rotator and pending triggers, breakables, static pickup cooldowns and dropped weapon pickups, bots (re-spawned with matching 3D models/team skins and restored live state), Domination and CTF objectives, in-flight projectiles, match timers/outcome, and `CVAR_SAVEGAME` cvars. Supports numeric (`1`), `slot<N>`, `s=<slot>`, and named slots, plus `u=<user>` and remembering the last used slot when omitted. A legacy `CServer.sve` fallback remains when `ShineNative.sav` is absent.
- `ShineNative` also exposes a shared Save/Load sub-window (`SUB_WINDOW_SAVE_LOAD = 5`) from the Main Menu (**Load Game**) and the in-game Pause Menu (**Save Game** / **Load Game**), with slot metadata display (`map`, mode, elapsed time, legacy marker), empty default slots (`slot0..slot9`) in Save mode, Delete, Back, scroll controls, and automatic resume/mouse-capture on load.
- `ShineWeb` mounts Emscripten `IDBFS` at `/persistent` (via `web/shine-web.js` and `-lidbfs.js`), restoring before startup and flushing to IndexedDB after writes so `Save/`, `Shine.toml` settings, `mission-unlocks/`, and `Screenshots/` persist across page reloads.
- Verified with unit and `enter.SLV` headless round-trip tests (`engine::savegame::tests`, `engine::bot_logic::parser::bot_roster_entry_format_spec_round_trips`, and `frontend::map_view::save_state::tests`).
- OG `Shine.exe` save/load still has unrelated gameplay regressions after loading (e.g. `enter` fan placement, pickup registration, and door activation) even with `savegame_fix.rs` avoiding the startup/runtime crashes.
