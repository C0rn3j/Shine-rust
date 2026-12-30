# Deterministic OG vs. `ShineNative` AI Debugging Guide

This guide documents how to run original `ShineEng.dll` (via our 32-bit Rust `Shine.exe` in headless `-dedicated` mode under Wine) and `ShineNative` deterministically side-by-side, capture structured `[AI_TRACE]` timelines plus OG's built-in `CIdealWorld` rule-scoring logs, and pinpoint the exact tick where bot behavior diverges.

---

## 1. Original Dedicated Server Mode (`Shine.exe -dedicated`)

`ShineEng.dll` includes a built-in headless dedicated server mode (`-dedicated`, `g_nIs_dedicated_server` at `base + 0x460ad4`, `InitializeServerClientSlots` `0x1013c8d0`):

- Sets `g_bClient_enabled = 0`, skipping OpenGL rendering, audio/CD init, HUD, and menus.
- Runs under Wine with **`DISPLAY` and `WAYLAND_DISPLAY` completely unset** (no Xvfb or GPU required).
- With `SHINE_FIXED_DT` enabled, 10 seconds of simulated match time completes in **< 0.5 seconds** of wall time.

### Key Console Commands & Cvars (`ShineEng.dll`)

| Command / Cvar | Syntax / Values | Notes |
| --- | --- | --- |
| `sv_GameType` | `DM`, `Team`, `CTF`, `Domination`, `Assault` | String cvar (not numeric). Must match the mode passed to `lev` (`GameRulesSelectGameTypeAndTask` `0x1004f040` compares against `"Domination"`, not `"Dom"`, otherwise it falls through to Single Player). |
| `lev` | `lev <map> <Deathmatch\|Team\|CTF\|Domination\|Assault>` | Loads `Data/Maps/<map>.slv`. Note: passing a bare `lev <map>` starts SinglePlayer with `g_nLevel_freeze_players = 1` waiting for a human client briefing; always pass the gametype argument in `-dedicated`. |
| `bot` | `bot <Script> [t=<1\|2>] [s=<0..9>] [n=<Name>] [m=<Model>]` | Spawns an AI bot (`Baster`, `LR300`, `Mario`, `Gregor`, `Ron`). Team `1` = Blue, `2` = Red. |
| `ai_write_bot_log` | `0` / `1` (`0x1017d0b0`) | Writes per-bot `CIdealWorld` logs to `Data/Cache/<BotName><Id>.log` (headers, positions, objectives, circumstances, mailbox, events, sentences). Text is CP1251-encoded. |
| `ai_ophistory` | `0` / `1` (`0x1017d218`) | Appends every evaluated sentence's `fP`, `iP`, `sP`, `ExRu`, `plus`, and per-rule `In / Out / d` deltas (both chosen and rejected alternatives) to `<BotName><Id>.log`. |
| `ai_event_logout` / `ai_objective_logout` / `ai_sentence_logout` | `0` / `1` (default `1`) | Fine-grained toggles for `.log` output. |
| `ai_write_bot_output` | `0` / `1` (`0x1017d1c8`) | Writes trace output to `Data/Cache/<BotName><Id>.out`. |
| `ai_write_bot_errors` | `0` / `1` (`0x1017d1f0`) | Writes AI script/runtime errors to `Data/Cache/<BotName><Id>.err`. |
| `ai_botsdump` | command (`0x10143d80`) | Dumps full `CIdealWorld` state snapshot to `Data/Cache/<BotName><Id>.aidump`. |

---

### Reading wrapped bot logs

The [message writer](../decomp/src/ShineEng/ideal_debug.cpp) at `0x100ef580`
sends messages shorter than 70 bytes directly to the timestamped logger.
For longer messages it searches offsets 55–79 for whitespace or punctuation,
falling back to 60 bytes. A slash, backslash, minus or plus at the break
appears on both lines. Continuations use the fixed prefix at `0x1017d268`.
The [page header](../decomp/src/ShineEng/ideal_descriptions.cpp) at
`0x100dd350` lists objectives and circumstances as well as the owner's state.

## 2. Opt-In Deterministic & Trace Hooks in `Shine.exe`

Implemented in [src/win32_bridge/deterministic.rs](../src/win32_bridge/deterministic.rs) against baseline `Bin/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`). All hooks are **off by default** and enabled only by environment variables:

| Env Var | Behavior | Verified Hook Site (`ShineEng.dll`) |
| --- | --- | --- |
| `SHINE_DETERMINISTIC=1` | Shorthand for `SHINE_DETERMINISTIC_RNG=const:16383` and `SHINE_FIXED_DT=0.05` (unless overridden). | — |
| `SHINE_DETERMINISTIC_RNG` | `const[:N]` (default `16383` = `0x3fff`, so `rand01 = 16383/32767 ≈ 0.499985`, zeroing symmetric `(rand01 - 0.5)` jitter and forcing deterministic forward neighbor order in `SearchWaypointPathRecursive`) or `lcg[:seed]` (pinned MSVC LCG; ignores `srand()`). | IAT `rand` (`0x1561dc`) and `srand` (`0x156210`), cross-checked against `MSVCRT.dll` exports. |
| `SHINE_FIXED_DT` | Fixed frame delta in seconds (e.g. `0.05` = 20 Hz, `0.02` = 50 Hz). Eliminates wall-clock / Wine frame jitter. | `CALL AdvanceEngineFrameClock` (`0x13d742` -> `0x13d430`). |
| `SHINE_STARTUP_CMDS` | `;` or `\n`-separated console commands injected once into `CCmd` (`0x348d98`) on frame 1. | `CommandBufferAppendText` (`0x123b60`). |
| `SHINE_STOP_AT_TIME` | Sends `quit` and exits cleanly (`0`) once `g_nServer_active` (`0x3379f8`) != 0 and `g_flServer_game_time` (`0x29f908`) >= value. | Same clock hook (`0x13d742`). |
| `SHINE_MAX_FRAMES` | Safety frame limit (default `200000` when `SHINE_STOP_AT_TIME` is set) to prevent hangs. | Same clock hook (`0x13d742`). |
| `SHINE_AI_TRACE_OG` | `1` (`og-ai-trace.log`) or explicit path. Logs 10 Hz `[AI_TRACE]` lines with `pos`, `vel`, `yaw`, `hp`, `arm`, `weap`, `own_w`, `stuck`, `nav`, `obj`, `target`, `target_cls`, `wp=#<id>(x,y,z)`, `wish`, `btn`. | `CALL ThinkIdealWorldFrame` (`0x0f6863` -> `0x0cd300`) inside `ThinkBotObject`. |

Two consecutive `-dedicated` runs with `SHINE_DETERMINISTIC=1` produce **100% byte-for-byte identical** `[AI_TRACE]` output.

---

## 3. Matching Deterministic & Headless Mode in `ShineNative`

- `SHINE_AI_DETERMINISTIC=1` (or `const:<N>`): overrides `lcg_unit_f32` in [src/frontend/map_view/types.rs](../src/frontend/map_view/types.rs) to return `16383.0 / 32767.0` (`~0.499985`), matching `Shine.exe` under `const:16383`.
- `SHINE_AI_TRACE=1`, `SHINE_AI_TRACE_STEP=0.1`, `SHINE_AI_TRACE_OUT=<path>`: emits 10 Hz `[AI_TRACE]` lines matching `Shine.exe`'s schema from [src/frontend/map_view/sim_bots.rs](../src/frontend/map_view/sim_bots.rs).
- Headless CLI runner in [src/bin/shine_native.rs](../src/bin/shine_native.rs) (no SDL/OpenGL needed):

```sh
SHINE_AI_DETERMINISTIC=1 SHINE_AI_TRACE=1 SHINE_AI_TRACE_STEP=0.1 SHINE_AI_TRACE_OUT=/tmp/native.log \
  ./target/release/ShineNative --ai-trace \
    --data ../NMG/HTT/Data --map af --mode ctf \
    --bots "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300" \
    --duration 10.0 --dt 0.05 --start-time 1.0
```

Add `--pin-spawns "x,y,z,yaw;..."` to start bots at OG's exact landed coordinates so spawn-selection differences do not mask AI decision diffs.

---

## 4. Automated Side-by-Side Diff (`scripts/compare-ai.py`)

[scripts/compare-ai.py](../scripts/compare-ai.py) stages a disposable copy of `NMG/HTT` (never mutating the original install), runs `Shine.exe -dedicated` under Wine and `ShineNative --ai-trace` with matching parameters, aligns their 10 Hz `[AI_TRACE]` logs, prints a side-by-side timeline, flags the first target/position divergence, and automatically extracts & decodes (CP1251 -> UTF-8) the matching OG `Data/Cache/<Bot>*.log` scoring history around the divergence tick.

### Examples

```sh
# CTF on af (pins ShineNative spawns to OG's landed coordinates by default)
python3 scripts/compare-ai.py --map af --mode ctf --duration 10.0

# Deathmatch on enter
python3 scripts/compare-ai.py --map enter --mode dm \
  --bots "Baster s=0 n=Baster;LR300 s=0 n=LR300" --duration 10.0

# Save OG Data/Cache/*.log + both traces for deeper manual inspection
python3 scripts/compare-ai.py --map af --mode ctf --duration 15.0 --keep-dir /tmp/ai-diff-af

# Also compare spawn selection without pinning initial positions
python3 scripts/compare-ai.py --map enter --mode tdm --no-pin-spawns --duration 10.0
```

### Interpreting Diffs

1. Check the **First target divergence** timestamp `t` in the report.
2. Read the **OG `CIdealWorld` log excerpt** printed right below it:
   - `Run sentence :S_TakeItem; ... fP=...; plus=...;` shows the winning action and its total score.
   - `История оценивания:` lists each rule (`R_BaseOrgCtrl`, `R_BaseGetItem`, `CTF_R_Main`, `CTF_R_Carrier`, ...) with `In`, `Out`, and `d` delta.
   - `отброшенные альтернативы` lists every rejected candidate item/action and its exact score breakdown.
3. Compare against `ShineNative`'s `top=` item scores and logic in `src/frontend/map_view/sim_bots.rs` and `src/engine/ctf.rs`.
4. Remember the intentional non-OG patches documented in [AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md#13-shinenative-parity-notes--fixed-og-bugs) (Elektra ID `7` vs `6`, Shotgun aim, Rocket skill-0 gate, yaw-jitter overwrite, CTF human-closest `BaseDefender` tie-breaker).
