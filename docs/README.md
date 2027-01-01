# Game Documentation

Current-state reverse engineering references, implementation guides, checklists,
and subsystem stubs for *Hired Team: Trial Gold* (`Shine.exe`, `ShineEng.dll`,
`RendOGL.dll`, `RendD3D8.dll`, `ShineNative`, `ShineWeb`, and `ShineMap`).
Historical findings and proposed designs are not proof of runtime equivalence;
consult each document's stated limitations.

The project overview and build instructions are in [the root README](../README.md);
progress manifests and their format are in [progress](../progress/README.md).
Completed historical session handoffs are archived under `handoff-completed/`.

---

## Project Status, Tooling & Architecture

- [Project TODO](../TODO.md) and [302-callback AI parity audit](../TODO_AI.md)
- [RE database snapshot & backlog](RE-IMPROVEMENT.md)
- [Performance optimization & code splitting](OPTIMIZATION.md)
- [Rendering & performance profiling guide](PROFILING.md)
- [32-bit Windows launcher & DLL bridge (`Shine.exe`)](WIN32-BRIDGE.md)
- [Browser prototype (`ShineWeb`)](WEB-PORT.md)
- [Headless gameplay simulation checklist](HEADLESS-SIMULATION.md)
- [MSVC6 compiler behavior & matching reference](../decomp/MSVC6-BEHAVIOR.md)
- [ShineEng.dll byte-identical rebuild and verification](SHINEENG-DECOMP-HANDOFF.md)
- [Research history (chronological archive)](RESEARCH-HISTORY.md)

## File Formats & Map Tools

- [Shine file formats index](file-formats/README.md):
  [SLV](file-formats/SLV.md), [SES](file-formats/SES.md),
  [STX](file-formats/STX.md), [OFS](file-formats/OFS.md),
  [SMD](file-formats/SMD.md), [SMA](file-formats/SMA.md),
  [SMS](file-formats/SMS.md), [SDM](file-formats/SDM.md),
  [SCR](file-formats/SCR.md), [MAP](file-formats/MAP.md),
  [TXT](file-formats/TXT.md), [INI](file-formats/INI.md)
- [ShineMap user guide](ShineMap.md),
  [compiler research](ShineMap-compiler.md),
  [Rust implementation checklist](ShineMap-implementation.md), and
  [runtime audit](ShineMap-audit.md)
- [ShineRadiant `.map` reader/writer](ShineRadiant-map.md)
- [TrenchBroom upstream contribution checklist](TrenchBroom-upstream.md)

## Engine Core, Startup, UI & Configuration

- [Startup & initialization RE](STARTUP-RE.md)
- [Console commands & cvars](CONSOLE-COMMANDS.md)
- [Localization packs & asset inventory](LOCALIZATION-PACKS.md)
- [Frontend menus & UI windows](UI-MENUS-RE.md)
- [In-game HUD, scoreboard & overlays](HUD-RE.md)
- [Input & camera systems](INPUT-AND-CAMERA-RE.md)
- [Savegame & loadgame RE](SAVEGAME-RE.md)

## Rendering (`RendOGL.dll`, `RendD3D8.dll` & `ShineNative`)

- [RendOGL structure reconstruction](OPENGL-STRUCT-RE.md)
- [OpenGL improvements & modern GL 3.3 / WebGL 2.0 architecture](OpenGL_Improvements.md)
- [Render pipeline, sort queue & procedural bind order](RENDER-PIPELINE-AND-SORT-QUEUE-RE.md)
- [Portals, PVS, sky, fog & lightmaps](PORTALS-AND-PVS-RE.md)
- [Bump mapping (`RendD3D8.dll` EMBM & `RendOGL.dll` DOT3)](BUMP_MAPPING.md)
- [`RendD3D8.dll` vs `RendOGL.dll` differences](D3D8-DIFFERENCES.md)
- [Material settings audit](material-settings-audit.md)
- [Water procedures, WaterPhong & particle spray RE](WATER-AND-PARTICLES-RE.md)
- [First-person viewmodels, fire effects & dynamic lights](FIRST-PERSON-WEAPONS-AND-DLIGHTS-RE.md)
- [Pickups, items & model lighting](PICKUP-RENDERING-RE.md)
- [SMD animation blending & surface marks](SMD-ANIMATION-AND-MARKS-RE.md)
- [Smoke trails, debris trails & sorted billboard queue](SMOKE-TRAILS-AND-SPRITE-QUEUE-RE.md)
- [EffectLab rendering: OG vs `ShineNative`](LAB_RENDERING.md)

## Gameplay, Physics, Entities, Weapons & Animation

- [Game modes & match lifecycle](GAME-MODES-RE.md)
- [Domination mode RE](DOMINATION-RE.md)
- [World entities, triggers & movers](ENTITIES-AND-MOVERS-RE.md)
- [Movement, gravity & collision](PHYSICS-RE.md)
- [Patch collision RE](PATCH-COLLISION-RE.md)
- [Weapons: reloading, switching & animations](WEAPONS.md)
- [Sonic explosion mechanics](SONIC-EXPLOSION.md)
- [Projectile comparison suite](PROJECTILE-TESTING.md) and
  [regression testing handoff](PROJECTILE-HANDOFF.md)
- [Player animations, transitions & character shadows](ANIMATION-PLAYERS.md)
- [Original game animation speed investigation](ANIMATION-SPEED-BUG-HANDOFF.md)

## Bot AI

- [AI / bot behavior reference (`ShineEng.dll`)](AI-BEHAVIOR-RE.md)
- [Deterministic OG vs `ShineNative` AI debugging guide](AI-DEBUGGING.md)
- [AI parity debugging playbook & benchmark baseline](AI-PARITY-DIFF-HANDOFF.md)

## Audio, Video & Demos

- [Sound & audio RE (`ShineEng.dll` & `ShineNative`)](SOUND-RE.md)
- [CD audio RE](CD-AUDIO-RE.md)
- [Unused and missing audio audit](UNUSED-AUDIO.md)
- [AVI intro movie playback RE](AVI-RE.md)
- [Demos in `ShineNative`](DEMOS.md)
- [Demo recording implementation plan](DEMO-RECORDING-IMPLEMENTATION.md)

## Networking & Master Server

- [Networking RE (`ShineEng.dll`)](NETWORK-RE.md)
- [Status, kick & datagram security RE](STATUS-SECURITY-RE.md)
- [Master-server protocol research](MASTER-PROTOCOL.md)
- [Experimental HTT master server](MASTER-SERVER.md)
- [Native multiplayer networking design](NATIVE-NETWORKING.md)
