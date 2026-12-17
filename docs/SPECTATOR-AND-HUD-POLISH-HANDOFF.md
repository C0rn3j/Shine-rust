# Spectator, Console & Singleplayer Polish Handoff

Connected singleplayer, HUD, and rendering parity items to reverse in `/ShineEng.dll` / `/RendOGL.dll` and implement in `ShineNative` (avoid implementing multiplayer features):

1. **In-Game Taunt & Radio Command Menu (`ClientDrawAndHandleTauntMenu` `0x10025980` / `CommandMenuDrawAndHandleSelection`)**:
   - Reverse `ClientDrawAndHandleTauntMenu` and `CommandMenuDrawAndHandleSelection` in `/ShineEng.dll` and wire singleplayer/bot radio/taunt voice & HUD command menu in `ShineNative`.

2. **Frametime & Velocity Debug Graphs (`ClientDrawVelocityGraphs` `0x10021610` / `ClientDrawFrameTimeGraph` `0x10021860`)**:
   - Reverse `cl_ShowFPS` / `cl_ShowSpeed` / `cl_TimeGraph` in `/ShineEng.dll` and wire the console cvars + HUD graph overlays in `ShineNative`.

3. **In-Game Center Status & Pickup/Kill Feed (`ClientDrawCenterStatusString` `0x1001fad0` / `ClientDrawTimedOverlayText` `0x10045ea0`)**:
   - Reverse `ClientDrawCenterStatusString` and `ClientDrawTimedOverlayText` in `/ShineEng.dll` and add timed center-print / kill-feed / pickup notifications in `ShineNative`.
