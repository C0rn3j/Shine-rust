# TODO_AI: Native Engine & Renderer Parity Checklist

Current checklist for `ShineNative` (64-bit Linux) and `ShineNative.exe` (64-bit Windows) parity with the original C++ `Shine.exe` + `ShineEng.dll` + `RendOGL.dll` + `Bass.dll`.

> Updated against the live `src/` tree (HEAD `225d8639`). For active top-level items see [TODO.md](./TODO.md), and for detailed bot AI notes see [AI-BEHAVIOR-RE.md](./AI-BEHAVIOR-RE.md).

---

## Current Baseline (Implemented)

- [x] Startup & initialization: command-line parsing (`startup.rs`), `Profiles.ini` / `Shine.ini` / `Strings.ini` loading, command & cvar registration (`runtime.rs`).
- [x] Windowing & GL context: SDL3 + OpenGL window creation, fullscreen/windowed resolution, event loop & input translation (`sdl3_window/`).
- [x] Intro movies: RIFF/AVI Cinepak (`cvid`) + PCM decoder (`avi.rs`), SDL3 audio + OpenGL playback, `ESC` skip, `[Player] Intro_played` update.
- [x] Localization & codepage: language selection (`Game Options`), `Strings.ini` / `Interface.ini` / `credits.ini` / `Scripts` localization, `Data/Localization/<Language>/` pack overrides, raw single-byte codepage preservation (CP1250/CP1251/CP1252) for `.fnt` bitmap fonts.
- [x] Menus & sub-windows: `Interface.ini` `[MainWnd]` layout, animated sky/clouds + fog background, rotating 3D `DeskLogo.smd` with fire effector, `[SGWnd]` Single Player mission browser (`SingleRules.scr`), `[AboutWnd]` credits (`credits.ini`), `[MGWnd]` multiplayer UI panels, console overlay with tab completion (`console.rs`), in-game chat (`chat.rs`).
- [x] Console dispatch & screenshots: command dispatch (`console/dispatch.rs`, including `playdemo`, `screenshot`, `say`, `say_team`), `screenshot.rs` saving.
- [x] World & effector rendering: `.slv` geometry/collision/runtime/lightmaps, two-pass lightmapping, frustum/portal culling (`render_surfaces.rs`, `render_portals.rs`), BSP fog grids & quantized fog colors, animated sky/clouds, dynamic lights, water/grate detail UVs, chrome composition, `Ultra` world detail preset (`world_detail = 3`), `Sequence(..., Random)` parsing (`shader_effects.rs`).
- [x] Demos & audio: demo playback (`playdemo` / `map_demo.rs`, recorded camera roll, projection, pickup events, and particle randomness), OGG Vorbis menu/map music playback via SDL3 audio stream (`music.rs`), `.wav` SFX playback with approximate distance attenuation.
- [x] Asset parsers: `.slv`, `.smd`, `.sma`, `.sms`, `.eff` effectors, `.fnt` fonts, `.zip` resource archives, OGG music reader, UDP/packet codec primitives (`engine/network.rs`).

---

## 1. Engine Core, Console & Configuration

- [x] **Command execution loop**: queued command dispatch in `frontend/sdl3_window/console/dispatch.rs` (`playdemo`, `screenshot`, `say`/`say_team`, etc.).
- [x] **Tab completion & chat**: `frontend/sdl3_window/console.rs`, `frontend/sdl3_window/input.rs`, `frontend/sdl3_window/chat.rs`.
- [ ] **Remaining console parity**: command history (`Up`/`Down`), `cmdlist` / `cvarlist` commands, remaining unimplemented cvars (see [CONSOLE-COMMANDS.md](./CONSOLE-COMMANDS.md)).
- [ ] **Full config persistence**: `settings/options.rs` saves Display/Audio/Controls settings, but full `Shine.ini` / `Profiles.ini` round-trip parity (all keys, fullscreen/resolution persistence) remains incomplete.
- [ ] **Dedicated server mode (`-dedicated`)**: headless main loop without SDL3/OpenGL window, stdin/stdout console commands, server tick loop.
- [ ] **Save/Load (`savegame` / `loadgame`)**: original `save`/`load` are no-ops; `ServerWriteSaveGameFiles` (`0x10058410`) / `ServerLoadSaveGameFiles` (`0x10058730`) round-trip and slot format still need research & implementation.

---

## 2. Frontend Menus (`Interface.ini`) & HUD

- [x] **Single Player (`[SGWnd]`)**: wired to load `.slv` maps with `SingleRules.scr` roster/rules (`map_demo.rs`, `settings/loaders.rs`).
- [x] **About (`[AboutWnd]`)**: renders `credits.ini` (`render/sub_windows.rs`, `settings/loaders.rs`).
- [x] **Demo playback (`[DMWnd]`)**: working demo playback from `Data/Demos/`.
- [ ] **Multiplayer (`[MGWnd]`)**:
  - [x] UI panels present (`render/sub_windows.rs`, `settings/loaders.rs`, `input/menu_actions.rs`).
  - [ ] End-to-end listen/dedicated host server loop and live server browser (LAN UDP broadcast + Master Server query, ping, join/connect).
- [ ] **Settings (`[SetWnd]`)**:
  - [ ] Display tab: VSync, filtering, static lightmaps, FOV, approximate brightness, and `Ultra` world detail work; enumerated OS display modes, true gamma ramp, and fullscreen/resolution persistence remain unimplemented.
  - [ ] Audio tab: music & effects volume/mute work on live SDL streams; device selection and full sound engine parity remain unimplemented.
  - [ ] Controls tab: sensitivity, invert Y, captured/drag look, and core movement bindings work; remaining actions, mouse buttons, and raw-input selection remain unimplemented.
  - [ ] Player / Profile tab: full create/switch/delete profile parity.
- [ ] **In-game HUD**:
  - [x] Health, armor, crosshair, pickup notifications & 2-second HUD icon cycle (`sim/combat.rs`, mipmapped simple-item textures), hold-`Tab` frag scoreboard & CTF capture/flag preview.
  - [ ] Original scoring/ping parity, scrollable scoreboard overflow, and full escape/pause menu parity.

---

## 3. 3D World, Models & Effector Rendering (`RendOGL` Parity)

- [x] **World (`.slv`) rendering**: lightmapped geometry, frustum/portal culling, BSP fog grids, sky/clouds, dynamic lights, rotating `func_rotating` models with linked `trigger_multiple` toggles & pose-following collision.
- [x] **First-person & bot viewmodels/animations**: weapon pickup holster switch (`WeaponSwitchState::Holster`), bot standing/running weapon lowering animations, pistol attachment, shared chrome filtering, rigid shadows.
- [x] **Screenshots**: `frontend/sdl3_window/screenshot.rs`.
- [x] **Effector sequence `Random` keyword**: accepted inside `Sequence(...)` blocks in `shader_effects.rs`.
- [ ] **Remaining visual parity**:
  - [ ] Rotating brushes: bots, full swept pushing/crushing, mirror reflections, and exact trigger timing.
  - [ ] Bump mapping (DOT3 in `RendOGL`; `BumpEval`/`BumpScale`/`BumpOffset` are unused in shipped scripts).
  - [ ] Particle/weapon polish: subtle pistol casing smoke, grenade launcher smoke trail & explosion body, Elektra beam parity, Archaic Future acid color/ripple strength, pool waterline pixels.
  - [ ] True hardware/shader gamma ramp support.

---

## 4. Gameplay Simulation, Physics & Bot AI

- [x] **Bot AI entity & event foundations**:
  - [x] Parses `Scripts/*.map` entity records and single-player roster arguments.
  - [x] Instruction object bounded event type/subtype subscription slots + standalone exact-pair router (not yet wired to live gameplay callbacks).
  - [x] `src/frontend/map_view/deviation.rs`: GL (`100a8380`), RL (`100ab380`), and `OTHER` (`100ac8a0`) deviation callbacks implemented (trajectory/impact/fuse prediction, threat scoring, weighted choices, hazard checks).
- [x] **Grenade flight & bounce parity**: free flight, static bounces, settling, and fuse timing matched in projectile comparison suite.
- [ ] **Remaining gameplay & AI parity**:
  - [ ] Extend projectile comparisons to firing offsets, moving platforms, actor hits, damage, and knockback.
  - [ ] Wire live AI instruction callbacks (`S_Respawn` `0x100c45b0` deadline + attack-bit hold, etc.) and compare live deviation decisions, projectile memory, waypoint costs, and RNG order against `ShineEng.dll` (see [AI-BEHAVIOR-RE.md](./AI-BEHAVIOR-RE.md)).
  - [ ] Complete CTF rules, timing, flag models, and full bot navigation parity; evaluate Dijkstra pathing once OG AI parity is complete.
  - [ ] Bot shotgun reload sound/cadence mismatch (currently spam-fires without reload).

---

## 5. Networking & Multiplayer

- [x] **Packet codec primitives**: `src/engine/network.rs`.
- [ ] **UDP transport & protocol parity**: non-blocking client/server socket loop (`27960`), handshake/challenge, reliable command + unreliable snapshot channels, delta compression.
- [ ] **Prediction & interpolation**: client-side movement prediction + reconciliation, snapshot interpolation, lag compensation/ping display.
- [ ] **Master server & LAN**: LAN UDP broadcast discovery, master server heartbeat & server browser query.

---

## 6. Audio & Music (`Bass.dll` Parity)

- [x] **Music playback (`music.rs`)**: OGG Vorbis menu & map tracks via SDL3 audio stream with looping, track switching, and `Shine.ini` volume control.
- [ ] **3D / 2D SFX engine**: `.wav` SFX with approximate distance attenuation exist; stereo panning, missing ambient sounds, and in-game attenuation verification remain incomplete.
- [ ] **Menu & UI sounds**: button hover/click, console open/close, chat beep.

---

## 7. Demos, Video & Packaging

- [x] **Demo playback (`.dem`)**: complete/near-complete playback parity with recorded camera roll, projection, pickup events, and particle randomness.
- [ ] **Demo recording (`.dem`)**: finish recording parity (`frontend/sdl3_window/map_demo.rs`) with pause/seek/speed controls.
- [ ] **Windows `ShineNative.exe` polish**:
  - [ ] Attach app icon (`icon.rc`) and optional `-mwindows` subsystem once console diagnostics are no longer required.
  - [ ] Bundle/document 64-bit `SDL3.dll` alongside `ShineNative.exe` (and `libSDL3.so` on Linux).
- [ ] **Web / mobile**: touch controls for mobile web builds.
