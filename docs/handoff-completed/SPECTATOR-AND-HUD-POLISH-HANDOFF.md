# Spectator, Console & Singleplayer Polish Handoff (Completed)

## Completed & Verified

1. **In-Game Taunt & Radio Command Menu (`ClientDrawAndHandleTauntMenu` `0x10025980` / `CommandMenuDrawAndHandleSelection` `0x10024ff0`)**:
   - **Ghidra (`/ShineEng.dll`)**: Reversed `ClientDrawAndHandleTauntMenu` (`0x10025980`) and `CommandMenuDrawAndHandleSelection` (`0x10024ff0`); added plate comments on both.
   - **`ShineNative`** (`src/frontend/sdl3_window.rs`):
     - Added `T` key toggle for the 5-entry Taunt Menu (`1..5`, `0. Cancel`) emitting `<name>: <taunt>` to the HUD feed & console and playing a player voice sound.
     - Added `R` key toggle in team modes (`Team`, `CTF`, `Domination`, `Assault`) for the two-stage Team Radio Command Menu (stage 1: `Everyone` or teammate bot; stage 2: mode-specific `CTF`/`Domination`/`Assault` orders).

2. **Frametime & Velocity Debug Graphs (`ClientDrawVelocityGraphs` `0x10021610` / `ClientDrawFrameTimeGraph` `0x10021860`)**:
   - **Ghidra (`/ShineEng.dll`)**: Reversed `ClientDrawVelocityGraphs` (`0x10021610`), `ClientDrawFrameTimeGraph` (`0x10021860`), and `DrawDebugTelemetryGraph` (`0x10021280`); named `g_nCvar_scr_GraphVelocity` (`0x10172a48`), `g_nCvar_scr_GraphFrameTime` (`0x10172a70`), and `g_nDebug_graph_write_index` (`0x10299b18`); added plate comments on `0x10021610` and `0x10021860`.
   - **`ShineNative`** (`src/frontend/sdl3_window.rs`):
     - Added console cvars `scr_drawfps <0|1>`, `scr_graphframetime <0|1>`, `scr_graphvelocity <0|1>`, `scr_printspeed <0|1>`, and `scr_centertime <seconds>`.
     - Added `frame_time_samples` and `velocity_samples` ring buffers (256 samples) and rendered the green `Frame Time` and red `Client Velocity` telemetry graphs plus top-left FPS/speed readouts.

3. **In-Game Center Status & Pickup/Kill Feed (`ClientDrawCenterStatusString` `0x1001fad0` / `ClientDrawTimedOverlayText` `0x10045ea0`)**:
   - **Ghidra (`/ShineEng.dll`)**: Reversed `ClientSetTimedOverlayText` (`0x10046fe0`) and `ClientDrawTimedOverlayText` (`0x10045ea0`); added plate comments on both.
   - **`ShineNative`** (`src/frontend/sdl3_window.rs`):
     - Added `hud_feed` timed notification list (`scr_centertime` default `3.5s`) displaying frag notifications (`You fragged <bot>`) and taunt/radio messages centered at the top of the screen.
