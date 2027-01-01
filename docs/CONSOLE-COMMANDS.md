# `ShineNative` Console Commands and Cvars

## Original command parity checklist

Of **94 original command names**, **20 are blocked**.
The other 74 (including 3 original no-ops) have a dispatch
branch, including partial implementations. The [native reference](#general--match-commands)
below also includes native-only names.

Static audit: decoded the name arguments at all 94 direct calls to
`CommandRegister` (`0x10124430`) in the [baseline ShineEng.dll](../AGENTS.md).
The 74 calls in `RegisterGameCommands` match `GAME_COMMANDS` in
[runtime.rs](../src/engine/runtime.rs); the other 20 come from command system
(6), client demos (5), network (4), screen (2), joystick, CD and `path` setup.
`CommandExecuteText` (`0x101245a0`) also checks aliases and cvars separately.
User-defined aliases and the engine/renderer cvars below are excluded from
the 94. Availability can depend on initialization and game mode.

Coverage means typing the name reaches a branch in
[`execute_console_line`](../src/frontend/sdl3_window/console.rs).
Stored handler addresses, autocomplete, key bindings and menu actions alone
don't qualify. Staged SDL tests cover selected local behaviors; the counts
measure dispatch coverage, not exact equivalence with the DLL.

### Blocked commands without handlers (20)

- [ ] Command forwarding: `cmd`
- [ ] Hardware: `joy_advancedupdate`, `vr_ResetTrackers`
- [ ] Client connection and sign-on: `connect`, `reconnect`, `prespawn`, `begin`
- [ ] Discovery and master server: `serlist`, `getmasterdata`, `stopmasterdata`
- [ ] Server administration and diagnostics: `listen`, `maxplayers`, `net_stats`
- [ ] Teams: `joinmenu`, `setteam`, `observer`
- [ ] Remote demo recording: `recordclient`
- [ ] Waypoint authoring: `build_all_rmaps`, `buildrmap`, `savermap`

### Implemented compatibility names (3)

- [x] `path`, `load`, `save` all register the same immediate return (`RET` at
  `0x100041f0`). They accept and ignore arguments without reading or writing files. Actual original saves use
  `savegame` and `loadgame`.

### Subsystem blockers

- `connect`, `reconnect`, `prespawn`, `begin`, `cmd`, `recordclient`:
  [network.rs](../src/engine/network.rs) has handshake codecs and datagram
  helpers. The SDL loop has no live client channel, sign-on state machine,
  server command forwarding or incoming snapshot stream to record. This
  also blocks the original `spawn` and remote `disconnect` behavior.
- `listen`, `maxplayers`, `net_stats`: no listening server, connected client
  slots, or transport counters in `Sdl3Window`. `EngineFrameState.server_active`
  also describes offline matches; toggling it would not open a server.
- `serlist`, `getmasterdata`, `stopmasterdata`: the native frontend has no
  LAN discovery socket or cancellable master query and result store. The
  separate [master service](MASTER-SERVER.md) does not provide this client.
- `joy_advancedupdate`, `vr_ResetTrackers`: the [SDL bridge](../src/frontend/sdl3_window/ffi.rs)
  has neither joystick axis mapping nor a VR tracking device interface.

- `joinmenu`, `setteam`: the local match has no team selection menu or
  transition between teams. Bot targeting in `sim_bots.rs`, team scores in
  `session.rs` and flag interactions assume the player is on team 1.
  Changing the profile color alone leaves these systems on the old team.
- `observer`: the free camera in `player_loop.rs` returns before the bot
  simulation. Spectating requires an independently running match with the
  player removed from targeting, collision, scoring and objectives.
- `buildrmap`, `build_all_rmaps`: `sim.rs` augments an existing patrol graph
  with traversal links. It cannot generate the initial reference points,
  reachability and mover frames from a level, including in batch mode.
- `savermap`: `bot_logic.rs` resolves IDs and merges several edge types into
  one neighbor list. There is no lossless writer retaining the source
  entities, trigger fields and distinction between authored and runtime links.

### Functional names with native handlers (71)

- [x] `save`, `savegame`, `load`, `loadgame`: full native slot serialization (`ShineNative.sav`, v1) covering player state, lifts/doors/trains and area portals, rotating brushes, breakables, static and dropped pickups, bots (re-spawned with models and team skins), Domination and CTF objectives, in-flight projectiles, triggers, match timers/outcome, and `CVAR_SAVEGAME` cvars (see [SAVEGAME-RE.md](SAVEGAME-RE.md)). Accepts numeric (`1`), `slot<N>`, `s=<slot>`, or safe named slots, plus `u=<user>`. OG `Shine.exe` compatibility is not required; legacy `CServer.sve` fallback remains if `ShineNative.sav` is absent.

- [x] `weapon`, `weapnext`, `weapprev`: local weapon selection and cycling
  (see below). Network forwarding is still pending.
- [x] `echo`: case-insensitive, with quoted arguments.
- [x] `dir`, `restart`, `stopdemo`: map directory, local restart and demo playback controls.
- [x] `zoomon`, `zoomoff`: local camera and mouse sensitivity; no server forwarding.
- [x] `screenshot`: numbered 24-bit TGA capture.
- [x] `alias`, `exec`, `wait`: local command sequences and scripts (see below).
- [x] `bind`, `unbind`, `isbinded`: session keyboard overrides. Mouse and joystick bindings, held actions and persistence remain open.
- [x] `Togglemenu`, `pause`, `botcommand`, `taunt`: local menus. No server pause broadcast or network messages.
- [x] `color`: local profile and preview. Team switching, flag drops and server updates remain open.
- [x] `lev`, `changelevel`, `mapsloop`, `nextmap`: local loading and manual rotation. Full script grammar, server transitions and automatic rotation remain open.
- [x] `god`, `notarget`, `fly`: local gameplay toggles; original multiplayer cheat restrictions remain open.
- [x] `say`, `say_team`, `tell`, `message`, `teammessage`, `score`, `getscore`, `ping`: local UI and session data only.
- [x] `startdemos`, `demos`: local playlist playback.
- [x] `ParseCommandLine`, `sizeup`, `sizedown`, `PlayIntro`, `aviplay`: process arguments, world viewport and movies.
- [x] `bot`, `bornbot`, `removebot`, `kick`, `ai_botsdump`: offline roster controls.
- [x] `loadrmap`, `RecalcJumpPads`, `ClearMGMFrames`: active patrol graph only.
- [x] `statmem`, `ClearCache`: native sound cache diagnostics and eviction.

Known gaps to address:

- [ ] `spawn`: implement the server sign-on step. Native currently treats it as `respawn`.
- [ ] `give`: local items work; original server cheat authorization remains open.
- [ ] `status`, `name`, `disconnect`: cover server/client reporting, network updates and connection teardown. Native handles local state.

Other handlers to verify against original behavior: `quit`, `version`,
`noclip`, `kill`, `drop`, `usemedipack`, `record`, `stop`, `play`, `timedemo`.
In particular, test these in the relevant client/server modes and check demo
interoperability.

## Unfinished Cvars Checklist (Non-D3D8)

Of **460 original non-D3D8 cvars** (`329` `ShineEng.dll` + `82` shared `r_*` + `49` `RendOGL.dll` `gl_*`), **304** have live dispatch handlers (all 43 actionable items below are now wired and checked off) and **156** remain deferred below. The 27 Direct3D 8 cvars (`d3d8_*`) are out of scope and will not be implemented.

### Actionable / Wireable in `ShineNative` (43 cvars — completed)

Console, HUD, window, input & general engine (14):
- [x] `cg_ShowEvents` (default `0`)
- [x] `con_Enable` (default `0`)
- [x] `con_predict` (default `2`)
- [x] `con_ScreenStatFont` (default `0`)
- [x] `FilterTime` (default `0`)
- [x] `hostname` (default `UNNAMED`)
- [x] `in_initmouse` (default `1`)
- [x] `NoExit` (default `0`)
- [x] `scr_printrenderstatus` (default `0`)
- [x] `ShowActivate` (default `0`)
- [x] `TeamPlay` (default `0`)
- [x] `temp1` (default `0`)
- [x] `vid_XPos` (default `0`)
- [x] `vid_YPos` (default `0`)

Mover default sounds & remaining movement physics (10):
- [x] `g_DefaultDoorBlockSound` (default ``)
- [x] `g_DefaultDoorRunSound` (default `elevator/fast_platf_go.wav`)
- [x] `g_DefaultDoorStaiSound` (default ``)
- [x] `g_DefaultDoorStartSound` (default `elevator/fast_platf_start.wav`)
- [x] `g_DefaultDoorStopSound` (default `elevator/fast_platf_end.wav`)
- [x] `g_usedefaultMGMsounds` (default `1`)
- [x] `pl_ladder_h_deccel` (default `150`)
- [x] `pl_smooth_move` (default `1`)
- [x] `sv_floor_stopvelocity` (default `100`)
- [x] `sv_laddercontrol` (default `0.33`)

Renderer (`r_*`) & OpenGL (`gl_*`) (19):
- [x] `GL_EXT_texture_filter_anisotropic` (default `0`)
- [x] `gl_BumpMode` (default `1`)
- [x] `gl_BumpShadowing` (default `0`)
- [x] `gl_Ignore_Errors` (default `0`)
- [x] `gl_Log` (default `0`)
- [x] `gl_MaxTextureSize` (default `0`)
- [x] `gl_NoHWfog` (default `0`)
- [x] `r_BorderTexture` (default `Detail/darkgrn`)
- [x] `r_Custom_Offs_Viewmodel` (default `0`)
- [x] `r_DetailDefault` (default `Detail/dirty`)
- [x] `r_Intensity` (default `1`)
- [x] `r_LogUsedTextures` (default `0`)
- [x] `r_MotModelLodBias` (default `250`)
- [x] `r_MotModelNoDeform` (default `0`)
- [x] `r_OverbrightBits` (default `1`)
- [x] `r_Shininess` (default `15`)
- [x] `r_ShowLightInfo` (default `0`)
- [x] `r_Terrains` (default `1`)
- [x] `r_VertexLight` (default `0`)

### Deferred / Blocked on Subsystems or Legacy Hardware (156 cvars)

Multiplayer networking & prediction (18):
- [ ] `cg_ErrorDecay`
- [ ] `cg_NoPredict`
- [ ] `cg_NoPredictItems`
- [ ] `cl_MaxPackets`
- [ ] `cl_PacketDup`
- [ ] `cl_ShowNet`
- [ ] `net_crypt`
- [ ] `net_publishmystatus`
- [ ] `net_showObjsEfficiency`
- [ ] `Rate`
- [ ] `scr_GraphNet`
- [ ] `scr_GraphNetScale`
- [ ] `Snaps`
- [ ] `sv_Inactivity`
- [ ] `sv_loadtimeout`
- [ ] `sv_maxRate`
- [ ] `sv_numplayers`
- [ ] `sv_timeout`

AI debug & tracing (13):
- [ ] `ai_accuracy_correct`
- [ ] `ai_besttrace`
- [ ] `ai_create_debug_markers`
- [ ] `ai_create_MGM_links`
- [ ] `ai_event_logout`
- [ ] `ai_fasttrace`
- [ ] `ai_objective_logout`
- [ ] `ai_ophistory`
- [ ] `ai_sentence_logout`
- [ ] `ai_trace_stats`
- [ ] `ai_write_bot_errors`
- [ ] `ai_write_bot_log`
- [ ] `ai_write_bot_output`

Legacy audio backends & hardware mixer (37):
- [ ] `a3d_Bloat`
- [ ] `a3d_Distance`
- [ ] `a3d_DopplerFactor`
- [ ] `a3d_FogEq`
- [ ] `a3d_Geometry`
- [ ] `a3d_HardwareOnly`
- [ ] `a3d_MaxDistance`
- [ ] `a3d_MinDistance`
- [ ] `a3d_NumPolys`
- [ ] `a3d_Occ_Eq`
- [ ] `a3d_OccFactor`
- [ ] `a3d_PolyKeep`
- [ ] `a3d_PolyReflectSize`
- [ ] `a3d_PolySize`
- [ ] `a3d_RefDelay`
- [ ] `a3d_RefGain`
- [ ] `a3d_RollOffFactor`
- [ ] `a3d_UseOcclusions`
- [ ] `a3d_UseReflections`
- [ ] `a3d_WaterEq`
- [ ] `ds3d_DistanceFactor`
- [ ] `ds3d_DopplerFactor`
- [ ] `ds3d_EAXEnvironment`
- [ ] `ds3d_MaxDistance`
- [ ] `ds3d_MinDistance`
- [ ] `ds3d_RolloffFactor`
- [ ] `ds3d_UseEAX`
- [ ] `ds_MixAhead`
- [ ] `ds_OnlyHW`
- [ ] `ds_PrimaryBuffer`
- [ ] `s_Bits`
- [ ] `s_Channels`
- [ ] `s_Frequency`
- [ ] `s_MusBits`
- [ ] `s_MusFrequency`
- [ ] `s_StereoMusic`
- [ ] `swave_MixAhead`

Joystick, VR tracker & VirtuSphere hardware (28):
- [ ] `in_InitJoystick`
- [ ] `joy_Advanced`
- [ ] `joy_advaxisr`
- [ ] `joy_advaxisu`
- [ ] `joy_advaxisv`
- [ ] `joy_advaxisx`
- [ ] `joy_advaxisy`
- [ ] `joy_advaxisz`
- [ ] `joy_ForwardSensitivity`
- [ ] `joy_ForwardThreshold`
- [ ] `joy_Name`
- [ ] `joy_Pitch`
- [ ] `joy_PitchSensitivity`
- [ ] `joy_PitchThreshold`
- [ ] `joy_SideSensitivity`
- [ ] `joy_SideThreshold`
- [ ] `joy_wwhack1`
- [ ] `joy_wwhack2`
- [ ] `joy_YawSensitivity`
- [ ] `VirtuSphere`
- [ ] `VirtuSphere_go_forward`
- [ ] `VirtuSphere_smooth_move`
- [ ] `vr_InitTracker`
- [ ] `vr_tracker_dll_name`
- [ ] `vr_tracker_head_port_name`
- [ ] `vr_tracker_server_name`
- [ ] `vr_tracker_weapon_port_name`
- [ ] `vr_WeaponTracker`

Legacy OpenGL 1.x vendor extensions, WGL & fixed-buffer caps (35):
- [ ] `GL_3DFX_gamma_control`
- [ ] `gl_AllowSoftware`
- [ ] `GL_ARB_multitexture`
- [ ] `GL_ARB_pbuffer`
- [ ] `GL_ARB_pixel_format`
- [ ] `GL_ARB_texture_compression`
- [ ] `gl_DrawBuffer`
- [ ] `gl_Driver`
- [ ] `GL_EXT_bgra`
- [ ] `GL_EXT_Compiled_Vertex_Array`
- [ ] `GL_EXT_paletted_texture`
- [ ] `GL_EXT_secondary_color`
- [ ] `GL_EXT_separate_specular_color`
- [ ] `GL_EXT_texture_cube_map`
- [ ] `GL_EXT_texture_env_add`
- [ ] `gl_MipProcedures`
- [ ] `GL_NV_fence`
- [ ] `GL_NV_register_combiners`
- [ ] `GL_NV_texgen_emboss`
- [ ] `GL_NV_texgen_reflection`
- [ ] `GL_NV_texture_env_combine4`
- [ ] `GL_NV_texture_rectangle`
- [ ] `GL_NV_texture_shader`
- [ ] `GL_NV_vertex_array_range`
- [ ] `GL_NV_vertex_program`
- [ ] `gl_PreBuildGeometry`
- [ ] `gl_Primitives`
- [ ] `gl_RB_Tris`
- [ ] `gl_RB_Verts`
- [ ] `gl_Round_Down`
- [ ] `GL_SGIX_depth_texture`
- [ ] `GL_SGIX_shadow`
- [ ] `gl_SquareTextures`
- [ ] `gl_Stereo`
- [ ] `gl_UseExtensions`

Legacy display-mode, fixed-pipeline & Win32 diagnostics (25):
- [ ] `cl_Stereo_Separation`
- [ ] `fpu_precision`
- [ ] `Log`
- [ ] `new_game_test`
- [ ] `r_displayRefresh`
- [ ] `r_MeasureOverdraw`
- [ ] `r_MotModelRenderType`
- [ ] `r_NoHWgamma`
- [ ] `r_PalettedTextures`
- [ ] `r_QuantizeDither`
- [ ] `r_RB_AlwaysColors`
- [ ] `r_TexResampleType`
- [ ] `r_TextureBits`
- [ ] `r_UseHWEffectors`
- [ ] `r_UseMultitexture`
- [ ] `registered`
- [ ] `ShowTrace`
- [ ] `sv_PrecacheModels`
- [ ] `v_writeavi`
- [ ] `vid_AlphaDepth`
- [ ] `vid_ColorDepth`
- [ ] `vid_StencilDepth`
- [ ] `vid_ZDepth`
- [ ] `w_volume_buhh_write_debud_tga`
- [ ] `write_orgs`

Direct3D 8 (27 cvars — out of scope, will not be implemented):
- `d3d8_*` (see [Original Direct3D 8 CVars](#original-direct3d-8-cvars-rendd3d8dll--27-cvars)).

## Console Shortcuts
- `Ctrl+V` / `Shift+Insert` (macOS `Cmd+V`): Paste sanitized clipboard text at the cursor (max 256 characters; multi-line text joins non-empty lines with `; `).
- `Ctrl+C` / `Ctrl+Insert` (macOS `Cmd+C`): Copy the current console input line, or the last non-empty output line when the input is empty.
- `Ctrl+Shift+C` (macOS `Cmd+Shift+C`): Always copy the last non-empty console output line.
- `Ctrl+X` (macOS `Cmd+X`): Cut the current console input line to the clipboard.

## Scripts and aliases

In the original [command buffer](../decomp/src/ShineEng/commands.cpp),
`0x10123c80` removes a line before invoking its handler. Newlines always
split commands; semicolons split them only outside double quotes. `exec`
and aliases prepend text to the remaining buffer, while `wait` ends the
current pass. Dispatch at `0x101245a0` checks registered commands first,
then aliases, then [console variables](../decomp/src/ShineEng/console_variables.cpp)
at `0x101262c0`. A variable queried without a value prints both its current
and default strings.

- `ParseCommandLine`: Replay `+command` groups from the current process arguments. A new `+` or `-` argument ends the preceding group. This runs on request.

- `bind <key> "<commands>"`: Run a command sequence once per key press during
  gameplay. Accepts letters, digits, Space, Tab, Enter, arrows (`up`, `down`,
  `left`, `right`) and F2–F12. Example: `bind F5 "zoomon; screenshot"`.
- `unbind <key>`: Disable that key's gameplay action for the session, including
  its default. Menu and console shortcuts are unaffected.
- `isbinded <key>`: Show the session binding or recognized native default.

- `alias <name> "<commands>"`: Define or replace a case-insensitive shortcut
  for this session. Type its name to run it. Built-in handlers take precedence.
- `wait`: Pause the command sequence until the next SDL event poll. The game
  keeps running.
- `exec <filename.cfg>`: Run a trusted UTF-8 console script before the rest of
  the current sequence. Put the file in `Scripts/` beside `Shine.toml`
  (create the folder if needed). Quote filenames containing spaces. Native
  accepts regular `.cfg` files only, without subdirectories or symlinks.

Separate commands with newlines or unquoted semicolons. In scripts, start
comment lines with `//`. For example, save this as `Scripts/hello.cfg` and
type `exec hello.cfg`:

```text
alias greet "echo Hello; wait; echo Back next frame"
greet
echo "Finished; this semicolon is text"
```

Only the submitted line enters console history. Native limits pending text
to 64 KiB, processes at most 1,024 statements per pass (discarding excess),
and allows up to 64 combined script and alias expansions before the queue
drains, including across `wait` boundaries.

## Chat and scores

These commands use the current local match. Messages appear in the console
and HUD. No packets are sent and bots do not process chat.

- `say <text>` / `say_team <text>`: Display a public or team-labelled message.
- `tell <name> <text>`: Show a private message addressed to a local roster name. Quote names containing spaces.
- `message` / `teammessage`: Open a public or team chat prompt. Enter sends text literally, including semicolons. Escape cancels.
- `score`: Print roster slots, names, frags, deaths and local ping.
- `getscore <slot>`: Print one row. Slot 0 is the local player; bots follow in roster order.
- `ping`: List local participants with zero network latency. This is not a network measurement.

## General & Match Commands
- `sizeup` / `sizedown`: Increase or decrease the centered 3D viewport by 10 percentage points, leaving the HUD at full size.
- `viewsize [percent]`: Show or set the viewport size (30–100; default 100).
- `lev <map> [mode]`: Start a local map with `SinglePlayer` (default),
  `Deathmatch`, `Team`, `CTF`, `Domination` or `Assault` rules. Clears the
  map loop on success. Bare `lev` with a map uses single-player rules without
  campaign briefing or progression.
- `changelevel <map>`: Load a different map with the active local mode and
  score/time limits. Players, scores and bots are not transferred.
- `mapsloop <list>`: Read `Data/Scripts/<list>.txt` and start the first map.
  The native parser accepts one field per line: `Map`, `GameType`, `Profile`,
  repeated `Bot`, `TimeLimit` (minutes), and `FragLimit`, `CaptureLimit` or
  `PointsOfVictory`. Each new `Map` starts another entry. Example:

  ```text
  Map = enter
  GameType = Deathmatch
  Map = rng
  GameType = Domination
  PointsOfVictory = 25
  ```

- `nextmap`: Advance the loaded list, wrapping to its first entry after the last.
- `pause` / `Togglemenu`: Open or close the local pause menu during a match. Gameplay resumes on closing it.
- `taunt`: Toggle the taunt menu. Pick 1–5 or cancel with 0.
- `botcommand`: Toggle the team radio menu. Choose a recipient and order with the number keys; 0 cancels.
- `help`: Prints a short selection of commands.
- `echo [text ...]`: Prints arguments separated by spaces. Quotes preserve internal spacing; bare `echo` prints a blank line.
- `maps`: Lists discovered original and custom maps.
- `dir`: Scans `Data/Maps` for `.slv` files and prints each filename, size in KiB and map title. Falls back to the filename stem for missing titles and flags unreadable map data.
- `restart`: Reloads the current local match from the same map file, retaining the campaign mission or custom map pack and resetting match progress. Only the no-argument form is implemented.
- `version`: Prints the `ShineNative` runtime version string.
- `status`: Prints the active map, mode and roster when playing, plus resolution, fullscreen state, profile and map counts.
- `clear`: Clears the console output history.
- `screenshot`: Saves the next game or menu frame before drawing the console.
  Uses the first free filename from `Shine00.tga` to `Shine99.tga` in
  `Screenshots/` beside `Shine.toml`. Reports an error if all slots are taken.
  Multiple requests before the next frame produce one image.
  The original [ShineEng command](../decomp/src/ShineEng/console_draw.cpp)
  (`10141790`) checks the same 100 names with `fopen` in the configured
  save path, calls the renderer capture slot immediately and passes its
  buffer to `WriteTgaImageFile24`.
- `quit` / `exit`: Exits `ShineNative`.
- `map <mapname>`: Loads a `.slv` map directly into a single-player match.
- `disconnect`: Leaves the current match and returns to the main menu.
- `respawn` / `spawn`: Moves a living player to a map spawn point. After death, hold attack past the two-second cooldown to respawn. Release attack and jump before firing or jumping again.
- `kill`: Suicides the local player.
- `weapon <0-8>`: Selects an owned weapon by zero-based ID (`0` is the pistol). Direct selection allows an empty weapon.
- `zoomon` / `zoomoff`: Zoom in or restore the normal view over 0.15 seconds of gameplay. Mouse sensitivity scales with vertical field of view while zoom is enabled. Reversing mid-transition continues from the current angle.
- `weapnext` / `weapprev`: Cycle forward or backward through owned weapons with enough ammo to fire, wrapping at either end. Selection uses the normal holster animation and queues while busy.
- `drop [weapon]`: Drops the active weapon (or specified weapon).
- `usemedipack`: Uses a carried medipack (tactical mode).
- `writeconfig`: Saves current settings to disk.

## Bots and diagnostics

- `bot <logic> [m=model] [t=1|2] [n=name]` and `bornbot` with the same arguments:
  add a bot at a free map spawn, up to 32. Example: `bot mario n=Alice`.
  Both use the local roster loader; neither places a bot at the crosshair.
- `removebot <name>` / `kick <name>`: remove the first matching local bot
  and its projectiles. Flag matches are excluded because carrier IDs depend
  on roster indices. Remote client kicks require a server.
- `ai_botsdump`: print each bot's name, health, weapon index, position and logic record count.
- `loadrmap`: reload the active map's `BotMaps/<map>_rmp` patrol graph and reset patrol targets.
- `RecalcJumpPads`: add missing estimated landing links and refresh teleport and hazard annotations. Existing links remain.
- `ClearMGMFrames`: reload navigation without moving-ground frames or their frame-only edges. `loadrmap` restores them. Neither command changes files.
- `statmem`: print cached sound entry count, decoded PCM bytes and map texture count. This covers only part of process memory.
- `ClearCache`: evict cached sound data and failed sound lookups. Live map textures remain allocated.

## Cheats & Debug Commands
- `give <classname>`: grant a local pickup by map classname, e.g. `give weapon_shotgun`, `give ammo_rockets` or `give item_health`.
- `god`: Toggle protection from combat, falls, hazards, bleeding and drowning. Explosive knockback and deliberate `kill` still work.
- `notarget`: Toggle exclusion from bots' enemy selection. Stray projectiles and splash damage can still hurt you.
- `fly`: Toggle flight with world and actor collisions. Use forward/back to follow the camera, jump to rise and fly-down to descend. Enabling `fly` turns off `noclip` and vice versa.
- `noclip`: Toggles noclip flight through world geometry.
- `give all`: Grants all weapons, full ammo, and tops up health/armor to `200`.

## Demo & Audio Commands
- `PlayIntro`: Replay `intronmg.avi` and `introhtt.avi` from the main menu.
- `aviplay <filename> [full]`: Play a movie from `Data/Video` using the startup movie player. Native always fits the movie to the screen. Escape skips it.
- `cd`: List music controls. `cd info` shows playback state, track and volume.
- `cd off` / `cd on`: Stop and disable, or re-enable, track requests. Startup audio restrictions still apply.
- `cd eject` / `cd close`: Simulate removing and reinserting the file-backed disc. Eject stops playback.
- `cd remap [tracks ...]`: List changed mappings or map logical tracks starting at 1. `cd remap 1 4` redirects track 2 to 4. Physical audio tracks are 2–8.
- `cd reset`: Stop playback, restore identity mappings and re-enable the virtual disc.
- `startdemos <name> [name ...]`: Play a repeating list from `Data/Demos`. The `.sdm` extension is optional. Playback advances on normal completion.
- `demos`: Restart the last playlist at its first entry. `stopdemo` stops the loop and retains the list. Use F1 or grave to open the console during playback.
- `record <name> [map]`: Optionally loads a map, then records under `Data/Demos` (default extension `.sdm`).
- `stop`: Stops recording.
- `stopdemo`: Ends playback (including a timed demo) and returns to the menu. Does nothing during ordinary gameplay or recording.
- `play <name>` / `playdemo <path>`: Plays a demo by name under `Data/Demos` or by explicit path.
- `timedemo <name>`: Benchmarks demo playback.
- `cd volume <0.0-1.0>`: Sets music volume.
- `cd play <track>` / `cd loop <track>` / `cd stop` / `cd pause` / `cd resume`: Controls CD/music track playback.

## Gameplay & Player Cvars
**Cvar parity summary (non-D3D8):** **304 / 460** original non-D3D8 cvars have live dispatch handlers in `ShineNative` (`ShineEng.dll`: 219 / 329, shared `r_*`: 71 / 82, `RendOGL.dll` `gl_*`: 14 / 49). The 27 D3D8-exclusive `d3d8_*` cvars are intentionally not planned.

Querying any cvar without an argument prints `"<name>" is "<value>" default is "<default>"`, matching OG `ConsoleVariableHandleCommand` (`0x101262c0`). (`name` and `color` are commands, so they print without `default is`.)
- `bodyque_time [float >= 0]`: Sets how many seconds `bodyque` corpses persist before despawning (default `10`).
- `CaptureLimit [n]`: Gets or sets the CTF capture limit (`0` = unlimited, default `0`).
- `cg_Blood [0|1]`: Enables or disables blood particles and decals (default `1`, persists to `Shine.toml`).
- `cg_BrassTrail [0|1]`: Enables or disables ejected brass shell trails (default `1`, persists to `Shine.toml`).
- `cg_cartridgeCaseTime [seconds]`: Sets how long ejected shell casings remain visible (`0` disables shell ejection, default `3.5`, persists to `Shine.toml`).
- `cg_Gibs [0|1]`: Enables or disables gibs on lethal overkill damage (default `1`, persists to `Shine.toml`).
- `cg_IconItems [0|1]`: Toggles simple 2D pickup icons instead of 3D item models (default `0`, persists to `Shine.toml`).
- `cg_MarkTime [float >= 0]`: Sets how many seconds surface marks/decals persist (`0` disables spawning new marks, default `200`).
- `cg_NoFootSteps [0|1]`: Disables local footstep audio playback when set to `1` (default `0`).
- `cg_NoMarks [0|1]`: Disables bullet impact marks on world surfaces when set to `1` (default `0`, persists to `Shine.toml`).
- `cg_NoShadows [0|1]`: Disables actor shadows when set to `1` (default `0`, persists to `Shine.toml`).
- `cg_NoSound [0|1]`: Mutes gameplay SFX and ambient loops when set to `1` (default `0`).
- `cg_NoSplash [0|1]`: Disables water splash effects when set to `1` (default `0`, persists to `Shine.toml`).
- `cg_NoStepSounds [0|1]`: Disables footstep audio playback when set to `1` (default `0`).
- `cg_ShowEvents [0|1]`: Logs the count of gameplay events received each presentation tick when set to `1` (default `0`).
- `cg_SmokeTrail [0|1]`: Enables or disables rocket and grenade smoke trails (default `1`, persists to `Shine.toml`).
- `cl_alwaysrun [0|1]`: Toggles always-run movement mode (default `0`, persists to `Shine.toml`).
- `cl_AutoSwitch [0|1]`: Automatically switches to a newly picked-up weapon when set to `1` (default `0`, persists to `Shine.toml`).
- `cl_Color [int]`: Gets or sets the local player skin color index (default `0`, persists to `Shine.toml`).
- `cl_CrosshaireSize [pixels]`: Overrides crosshair size in pixels (`0` uses dynamic scaling, non-zero clamps to `4–128`, default `0`).
- `cl_CrosshaireType [0-12]`: Gets or sets the crosshair style index (default `1`, persists to `Shine.toml`).
- `cl_IdentityTarget [0|1]`: Shows the aimed target's name on the HUD (default `1`, persists to `Shine.toml`).
- `cl_Model [name]`: Gets or sets the local player model name (default `players/soldier`, persists to `Shine.toml`).
- `cl_Name [string]`: Gets or sets the local player display name (default `player`, persists to `Shine.toml`).
- `color [index]`: Command (not a cvar) that shows or sets the local profile color and refreshes the preview; team modes clamp invalid values to `1` (valid: `1` or `2`).
- `con_Enable [0|1]`: Allows (`1`) or blocks (`0`) opening the console with grave/F1 (native runtime starts enabled; OG default `"0"`).
- `con_predict [0-2]`: Controls console autocomplete (`0` disables Tab completion and popup, `1` allows Tab completion only, `2` shows popup and allows Tab completion; default `2`).
- `con_ScreenStatFont [0-3]`: Selects the bitmap font slot used for `scr_printspeed`, `scr_printrenderstatus`, and `r_ShowLightInfo` overlays (default `0`).
- `Developer [float]`: Gets or sets the developer mode level (default `0`).
- `FilterTime [0|1]`: Toggles frame delta-time smoothing/filtering state (stored; default `0`).
- `fov [degrees]`: Gets or sets the horizontal field-of-view angle (default `90`, range `50–120`, persists to `Shine.toml`).
- `FragLimit [n]`: Gets or sets the match frag limit in Deathmatch / Team modes (`0` = unlimited, default `0`).
- `g_allowPowerups [0|1]`: Allows or disables powerup pickups in local matches (default `1`).
- `g_dropableItems [0|1]`: Allows or blocks weapon dropping via `drop` (default `1`).
- `g_fallingDamage [0|1]`: Enables or disables player fall damage (default `1`).
- `g_forceRespawn [seconds]`: Sets extra delay after the 2-second death cooldown before automatic respawn (`0` disables auto-respawn, default `0`).
- `g_friendlyFire [0|1]`: Enables or disables teammate damage in team modes (default `1`).
- `g_weaponsStay [0|1]`: Keeps weapon pickups from entering respawn cooldown when picked up (default `0`).
- `hand <0|1|2>`: Sets the active player's first-person weapon handedness (`0` = right, `1` = left, `2` = center).
- `hostname [string]`: Gets or sets the server hostname printed by `status` (default `UNNAMED`).
- `in_initmouse [0|1]`: Enables (`1`) or disables (`0`) mouse-look delta processing in gameplay (default `1`).
- `Intro_played [0|1]`: Marks whether the startup intro movies have played (default `0`, persists to `Shine.toml`).
- `m_filter [0|1]`: Enables two-sample relative mouse delta smoothing when set to `1` (default `0`).
- `maxFPS [float >= 0]`: Caps main loop frame rate (`0` = uncapped, default `90`).
- `model <name>`: Sets the local player model and reloads the active match/preview model (e.g. `Mario`, `lr300`, `ron`, `baster`, `Gregor`).
- `name [string]`: Command (not a cvar) that shows or sets the local player name; quotes around names with spaces are optional.
- `NoExit [0|1]`: Disables level-exit trigger progression in multiplayer-style rules (stored/queryable; default `0`).
- `og_inaccuracy [0|1]`: Toggles original `ServerFireHitscanAndSpawnImpact` weapon spread (`1` = OG spread, `0` = pinpoint accuracy, default `1`).
- `Pausable [0|1]`: Allows or blocks pausing via the `pause` command (default `1`).
- `PointsOfVictory [n]`: Gets or sets the point limit in Domination / Assault modes (default `100`).
- `scr_centertime [0.5-30.0]`: Gets or sets how many seconds timed HUD center/feed messages remain visible (native default `3.5`).
- `scr_drawfps [0|1]`: Shows or hides the on-screen FPS counter (default `0`, persists to `Shine.toml`).
- `scr_drawinterface [0|1]`: Shows or hides the crosshair and gameplay HUD overlay (default `1`).
- `scr_GraphFrameTime [0|1]`: Shows or hides the live frame-time graph overlay (default `0`).
- `scr_GraphVelocity [0|1]`: Shows or hides the live horizontal velocity graph overlay (default `0`).
- `scr_printrenderstatus [0..10]` (default `0`, off): RendOGL's `DrawRendererStatusOverlay` (`0x2004bd50`) shows FPS and selects general batch counters (`1`), polygon detail (`2`), curves (`3`), models (`4`), client polygons (`5`), blended polygons (`6`), particles (`7`), triangle meshes (`8`), terrain (`9`), or texture and effector usage (`10`). FPS uses elapsed time over ten overlay calls. The general panel includes fence counts when enabled and overdraw when `r_MeasureOverdraw` is set.
- `scr_printspeed [0|1]`: Shows or hides the live horizontal speed readout in ups (default `0`).
- `ShowActivate [0|1]`: Logs window focus gained/lost events to the console when set to `1` (default `0`).
- `Skill [0-3]`: Gets or sets the bot difficulty level and updates `bot_damage_factor` (`1.5` at skill `3`, `1.0` otherwise; default `1`).
- `sv_ambient_volume [0.0-2.0]`: Scales ambient loop audio volume (default `0.5`).
- `sv_GameType [string]`: Gets or sets the server game mode string (default `DM`; supports `"sex"` for the Easter Egg gate).
- `sv_gravity [float >= 0]`: Gets or sets live map gravity in units/s² (default `800`).
- `sv_RuleModGame [Arcade|Tactical]`: Switches between Arcade and Tactical rules mode (default `Arcade`).
- `sv_weaponstay [0|1]`: Keeps weapon pickups from entering respawn cooldown when picked up (default `0`).
- `TeamPlay [0|1]`: Gets or sets the teamplay rules flag (stored/queryable; default `0`).
- `temp1 [float]`: General-purpose scratch float cvar (default `0`).
- `TimeLimit [minutes]`: Gets or sets the match time limit in minutes (`0` = unlimited, default `0`).
- `v_BobPitch [float]`: Sets view-bobbing pitch amplitude (default `0.002`).
- `v_BobRoll [float]`: Sets view-bobbing roll amplitude (default `0.002`).
- `v_BobUp [float]`: Sets vertical view-bobbing amplitude (default `0.005`).
- `v_DrawGun [0|1]`: Shows or hides the first-person weapon viewmodel (default `1`, persists to `Shine.toml`).
- `v_fov [degrees]`: Alias of `fov`; gets or sets the horizontal field-of-view angle (default `90`, range `50–120`, persists to `Shine.toml`).
- `v_Gun_X [float]`: Sets the viewmodel X offset and records it in the session cvar store (default `0`).
- `v_Gun_Y [float]`: Sets the viewmodel Y offset and records it in the session cvar store (default `0`).
- `v_Gun_Z [float]`: Sets the viewmodel Z offset and records it in the session cvar store (default `0`).
- `v_RunPitch [float]`: Sets forward-speed camera pitch tilt scale (default `0.002`).
- `v_RunRoll [float]`: Sets strafe-speed camera roll tilt scale (default `0.005`).
- `v_ThirdPerson [0|1]`: Toggles live third-person camera view, synced with F6 (default `0`).
- `v_ThirdPersonAngle [degrees]`: Sets the third-person camera yaw offset in degrees (default `0`).
- `v_ThirdPersonRange [10-500]`: Sets the third-person camera distance behind the player in units (default `50`).
- `v_zoomfov [1-160]`: Gets or sets the zoomed horizontal field-of-view angle for the current runtime (default `22`).
- `viewsize [30-100]`: Gets or sets the centered 3D viewport size percentage (default `100`).

## Audio, Video & OpenGL Cvars
- `gl_BumpMode [0-2]`: Selects bump-mapping mode (`RenderOptions::bump_mode`, stored/passed to renderer; default `1`).
- `gl_BumpShadowing [0|1]`: Toggles bump-map self-shadowing (`RenderOptions::bump_shadowing`, stored/passed to renderer; default `0`).
- `gl_Clear [0|1]`: Clears the color buffer with `r_SkyColor` when `r_DrawWorld` or `r_NoDraw` skips the scene (default `0`).
- `GL_EXT_swapcontrol [0|1]`: Enables or disables OpenGL VSync via `SDL_GL_SetSwapInterval` (default `1`, persists to `Shine.toml`).
- `GL_EXT_texture_filter_anisotropic [0|1]`: Enables or disables anisotropic texture filtering and reapplies live filters (default `0`, persists to `Shine.toml`).
- `gl_Finish [0|1]`: Calls `glFinish()` before swapping frames when set to `1` (native runtime starts disabled; OG default `"1"`).
- `gl_Ignore_Errors [0|1]`: Suppresses `glGetError()` console logging when `gl_Log` is enabled (default `0`).
- `gl_Log [0-2]`: Checks `glGetError()` before buffer swap and logs non-zero codes to the console when `> 0` and `gl_Ignore_Errors` is `0` (default `0`).
- `gl_MaxTextureSize [uint]`: Gets or sets the maximum texture dimension cap (stored/queryable; default `0`).
- `gl_NoHWfog [0|1]`: Disables hardware fog rendering when set to `1` (gates `RenderOptions::show_fog`; default `0`).
- `gl_OffsetFactor [float]`: Sets the `glPolygonOffset` slope factor for surface marks and decals (default `-1`).
- `gl_OffsetUnits [float]`: Sets the `glPolygonOffset` depth units for surface marks and decals (default `-2`).
- `gl_SwapInterval [0|1]`: Controls OpenGL swap interval / VSync via `SDL_GL_SetSwapInterval` (default `0`, persists to `Shine.toml`).
- `gl_TextureFilter [name]`: Sets and reapplies live texture filtering (`GL_NEAREST`, `GL_LINEAR`, `GL_NEAREST_MIPMAP_NEAREST`, `GL_LINEAR_MIPMAP_NEAREST`, `GL_NEAREST_MIPMAP_LINEAR`, `GL_LINEAR_MIPMAP_LINEAR`; default `GL_LINEAR_MIPMAP_NEAREST`, persists to `Shine.toml`).
- `s_CDVolume [0.0-1.0]`: Sets music playback volume (default `1`, persists to `Shine.toml`).
- `s_MusVolume [0.0-1.0]`: Sets music playback volume (default `0.8`, persists to `Shine.toml`).
- `s_NoMusic [0|1]`: Disables and stops music playback when set to `1` (default `0`, persists to `Shine.toml`).
- `s_NoSound [0|1]`: Mutes all SFX and music audio output when set to `1` (default `0`, persists to `Shine.toml`).
- `s_SfxVolume [0.0-1.0]`: Sets sound-effects playback volume (default `0.8`, persists to `Shine.toml`).
- `vid_FullScreen [0|1]`: Switches between windowed (`0`) and fullscreen (`1`) display mode (default `0`, persists to `Shine.toml`).
- `vid_Gamma [0.5-3.0]`: Sets display gamma exponent mapped to brightness percentage (default `1.2`, persists to `Shine.toml`).
- `vid_Height [480-4320]`: Sets the window/display height in pixels (default `480`).
- `vid_Width [640-7680]`: Sets the window/display width in pixels (default `640`).
- `vid_XPos [int]`: Gets or sets the SDL window horizontal position via `SDL_GetWindowPosition` / `SDL_SetWindowPosition` (default `0`).
- `vid_YPos [int]`: Gets or sets the SDL window vertical position via `SDL_GetWindowPosition` / `SDL_SetWindowPosition` (default `0`).

## Live Weapon, Sonic & Tactical Cvars (63 Cvars)
Backed directly by `WeaponRulesOverrides` (`query_cvar` / `set_cvar`, all included in console autocomplete):
- `bot_damage_factor [float >= 0]`: Multiplier applied to bot-inflicted damage against players (default `1`; `Skill 3` sets `1.5`).
- `pl_maxspeed [float > 0]`: Maximum player ground movement speed in units/s (default `320`).
- `tct_buhhh_kick_factor [float >= 0]`: Knockback multiplier applied by Sonic shockwaves in tactical mode (default `0.5`).
- `tct_critical_piersing [float >= 0]`: Piercing threshold that triggers organ bleeding in tactical mode (default `20`).
- `tct_drop_of_blood [float > 0]`: Accumulated bleed damage required to spawn a blood decal drop (default `1`).
- `tct_healthitem_in_tactical [0|1]`: Allows health pickup items to spawn/function in tactical mode (default `0`).
- `tct_knockback_factor [float >= 0]`: Global weapon knockback multiplier in tactical mode (default `1.0`).
- `tct_max_leg_damage [float > 0]`: Leg damage value at which jump speed clamps to `tct_min_jump_speed` (default `100`).
- `tct_max_organ_damage [float > 0]`: Maximum organ damage cap per hit location in tactical mode (default `100`).
- `tct_max_organ_piersing [float > 0]`: Maximum organ piercing cap per hit location in tactical mode (default `100`).
- `tct_medipack_damage_factor [float >= 0]`: Fraction of organ damage remaining after using a medipack (default `0.2`).
- `tct_medipack_piersing_factor [float >= 0]`: Fraction of organ piercing remaining after using a medipack (default `0.1`).
- `tct_medipack_power [float > 0]`: Base health restored by a medipack in tactical mode (default `100`).
- `tct_min_jump_speed [float >= 0]`: Minimum jump speed when legs are maximally damaged (default `120`).
- `tct_min_leg_damage [float >= 0]`: Leg damage threshold where jump-speed penalty starts (default `30`).
- `tct_piersing_damage [float >= 0]`: Bleed damage per tick caused by organ piercing (default `1`).
- `tct_piersing_factor [float >= 0]`: Multiplier converting hit damage into organ piercing (default `0.03`).
- `tct_self_radius_damage_factor [float >= 0]`: Self-damage multiplier for explosive splash radius hits (default `0.5`).
- `w_blaster_speed [float > 0]`: Travel speed of HyperBlaster bolts in units/s (default `1400`).
- `w_grenade_damage [int >= 0]`: Base damage of the grenade launcher (default `120`).
- `w_grenade_damage_radius [float > 0]`: Splash damage radius of grenades in units (default `120`).
- `w_grenade_delay [float > 0]`: Fuse delay of grenades in seconds before detonation (default `2.2`).
- `w_grenade_size [float > 0]`: Collision box size of grenades in units (default `8`).
- `w_grenade_speed [float > 0]`: Launch speed of grenades in units/s (default `700`).
- `w_hyperblaster_damage [int >= 0]`: Base damage per hyperblaster bolt (default `8`).
- `w_hyperblaster_kick [int]`: View/aim kick strength per hyperblaster shot (default `4`).
- `w_lead_dist_factor [int]`: Distance-falloff factor for hitscan lead/damage attenuation (default `2`).
- `w_machinegun_damage [int >= 0]`: Base damage per machinegun bullet (default `8`).
- `w_machinegun_hspread [int >= 0]`: Horizontal spread of the machinegun (default `350`).
- `w_machinegun_kick [int]`: View/aim kick strength per machinegun shot (default `8`).
- `w_machinegun_vspread [int >= 0]`: Vertical spread of the machinegun (default `350`).
- `w_max_lead_dist [float > 0]`: Maximum effective distance for hitscan lead/damage scaling (default `1800`).
- `w_missile_damage [int >= 0]`: Base damage of the rocket launcher (default `90`).
- `w_missile_damage_radius [float > 0]`: Splash damage radius of rockets in units (default `120`).
- `w_missile_size [float > 0]`: Collision box size of rockets in units (default `4`).
- `w_missile_speed [float > 0]`: Travel speed of rockets in units/s (default `950`).
- `w_pistol_damage [int >= 0]`: Base damage per pistol shot (default `8`).
- `w_pistol_hspread [int >= 0]`: Horizontal spread of the pistol (default `600`).
- `w_pistol_kick [int]`: View/aim kick strength per pistol shot (default `8`).
- `w_pistol_vspread [int >= 0]`: Vertical spread of the pistol (default `600`).
- `w_rifle_damage [int >= 0]`: Base damage per sniper rifle shot (default `65`).
- `w_rifle_delay [float > 0]`: Post-fire reload delay multiplier for the sniper rifle (default `2.12`).
- `w_rifle_kick [int]`: View/aim kick strength per sniper rifle shot (default `20`).
- `w_run_spread [float >= 0]`: Extra horizontal/vertical spread added while moving at full speed (default `0`).
- `w_shotgun_damage [int >= 0]`: Base damage per shotgun pellet (default `6`).
- `w_shotgun_hspread [int >= 0]`: Horizontal spread of shotgun pellets (default `500`).
- `w_shotgun_kick [int]`: View/aim kick strength per shotgun blast (default `8`).
- `w_shotgun_nlead [int > 0]`: Number of pellets fired per shotgun shot (default `12`).
- `w_shotgun_vspread [int >= 0]`: Vertical spread of shotgun pellets (default `500`).
- `w_sonic_gamma_of_wind [float >= 0]`: Decay/gamma factor for Sonic shockwave wind velocity (default `0.95`).
- `w_sonic_life_time [float > 0]`: Lifetime of a Sonic projectile/effect in seconds (default `3`).
- `w_sonic_shot_size [int > 0]`: Ammo consumed per Sonic shot (default `20`).
- `w_soniccloudmaxdamage [float >= 0]`: Maximum damage inside the lingering Sonic damage cloud (default `50`).
- `w_sonicdamagecloudradius [float > 0]`: Radius of the lingering Sonic damage cloud in units (default `160`).
- `w_sonicinitdamageradius [float > 0]`: Initial blast radius of the Sonic detonation (default `256`).
- `w_sonicmaxdamage [float >= 0]`: Direct Sonic projectile damage (updates both float and integer fields, default `20`).
- `w_sonicmaxquakeamplitude [float >= 0]`: Peak screen-shake amplitude from a Sonic detonation (default `500`).
- `w_sonicmaxshockwavedamage [float >= 0]`: Maximum radial shockwave damage of the Sonic detonation (default `150`).
- `w_sonicmaxwindspeed [float >= 0]`: Maximum outward push speed from the Sonic blast wind (default `2000`).
- `w_sonicpreparebuhhhtime [float >= 0]`: Charge/delay time before the Sonic shockwave detonates (default `0.7`).
- `w_sonicquake_h_waveamplitude [float >= 0]`: Horizontal wave amplitude ratio for Sonic screen shake (default `0.8`).
- `w_sonicquakewavelength [float > 0]`: Spatial wavelength of the Sonic shockwave quake (default `256`).
- `w_ssonic_speed [float > 0]`: Travel speed of Sonic projectiles in units/s (default `500`).

## Item Respawn & Movement Physics Cvars (41 Cvars)
Backed directly by `DoorSoundDefaults` (`g_*`), `ItemRespawnSettings` (`i_*`), and `MovementSettings` (`pl_*` / `sv_*`) on `MapWorld`, all included in console autocomplete:
- `g_DefaultDoorBlockSound [path]`: Default sound path for blocked doors/movers (stored on `MapWorld::door_sound_defaults`, not yet applied to parsed lifts; default ``).
- `g_DefaultDoorRunSound [path]`: Default looping sound path for moving doors/elevators (stored on `MapWorld::door_sound_defaults`, not yet applied to parsed lifts; default `elevator/fast_platf_go.wav`).
- `g_DefaultDoorStaiSound [path]`: Default stay/wait sound path for doors/movers (stored on `MapWorld::door_sound_defaults`, not yet applied to parsed lifts; default ``).
- `g_DefaultDoorStartSound [path]`: Default start sound path for doors/elevators (stored on `MapWorld::door_sound_defaults`, not yet applied to parsed lifts; default `elevator/fast_platf_start.wav`).
- `g_DefaultDoorStopSound [path]`: Default stop sound path for doors/elevators (stored on `MapWorld::door_sound_defaults`, not yet applied to parsed lifts; default `elevator/fast_platf_end.wav`).
- `g_usedefaultMGMsounds [0|1]`: Controls whether movers use default sound paths (stored on `MapWorld::door_sound_defaults`, not yet applied to parsed lifts; default `1`).
- `i_Respawn_Ammo [float >= 0]`: Respawn delay in seconds for ammo pickups (default `30`).
- `i_Respawn_Armor [float >= 0]`: Respawn delay in seconds for armor pickups (default `20`).
- `i_Respawn_Health [float >= 0]`: Respawn delay in seconds for standard health pickups (default `30`).
- `i_Respawn_Holdable [float >= 0]`: Respawn delay in seconds for holdable pack pickups (default `60`).
- `i_Respawn_MediPack [float >= 0]`: Respawn delay in seconds for medipack pickups (default `30`).
- `i_Respawn_Megalealth [float >= 0]`: Respawn delay in seconds for megahealth pickups (default `120`, preserving OG spelling).
- `i_Respawn_PowerUp [float >= 0]`: Respawn delay in seconds for powerup pickups (default `120`).
- `i_Respawn_RLauncher [float >= 0]`: Respawn delay in seconds for rocket launcher pickups (default `10`).
- `i_Respawn_Sonic [float >= 0]`: Respawn delay in seconds for Sonic weapon pickups (default `90`).
- `i_Respawn_Weapon [float >= 0]`: Respawn delay in seconds for standard weapon pickups (default `30`).
- `i_Team_Weapon [float >= 0]`: Respawn delay in seconds for weapon pickups in team modes (default `30`).
- `pl_Accelerate [float >= 0]`: Ground movement acceleration factor (default `10`).
- `pl_AirAccelerate [float >= 0]`: Air movement acceleration factor (default `2`).
- `pl_DuckScale [float >= 0]`: Speed scale applied while crouched (default `0.25`).
- `pl_FlightFriction [float >= 0]`: Friction coefficient during flight (default `3`).
- `pl_FlyAccelerate [float >= 0]`: Acceleration coefficient during flight (default `8`).
- `pl_Friction [float >= 0]`: Ground friction coefficient (default `6`).
- `pl_jump_speed [float >= 0]`: Upward jump impulse in units/s (default `300`).
- `pl_ladder_h_deccel [float >= 0]`: Horizontal deceleration on ladders when no directional input is held (default `150`).
- `pl_maxairspeed [float >= 0]`: Maximum wish speed in the air in units/s (default `320`).
- `pl_maxladder_h_speed [float >= 0]`: Maximum horizontal speed on ladders in units/s (default `50`).
- `pl_maxladderspeed [float >= 0]`: Maximum vertical climb speed on ladders in units/s (default `250`).
- `pl_smooth_move [0|1]`: Player movement smoothing toggle (stored in `MovementSettings`; default `1`).
- `pl_StopSpeed [float >= 0]`: Minimum speed threshold for ground friction deceleration (default `100`).
- `pl_SwimScale [float >= 0]`: Speed scale applied while swimming (default `0.5`).
- `pl_WadeScale [float >= 0]`: Speed scale applied while wading (default `0.7`).
- `pl_WaterAccelerate [float >= 0]`: Acceleration coefficient while swimming (default `4`).
- `pl_WaterFriction [float >= 0]`: Water drag coefficient scaled by water level (default `1`).
- `pl_waterjump_factor [float >= 0]`: Scale applied to jumps in shallow water / swimming (default `0.1`).
- `sv_floor_stopvelocity [float >= 0]`: Floor vertical stop velocity threshold (stored in `MovementSettings`; default `100`).
- `sv_laddercontrol [float >= 0]`: Ladder air/movement control factor (stored in `MovementSettings`; default `0.33`).
- `sv_maxvelocity [float >= 0]`: Per-axis player velocity clamp in units/s (`0` disables clamping, default `2000`).
- `sv_NoPhysics [0|1]`: Skips player movement and gravity integration when set to `1` (default `0`).
- `sv_nostep [0|1]`: Disables automatic stair/ledge step-up when set to `1` (default `0`).
- `sv_Speed [float >= 0]`: Base player wish speed in units/s (default `320`).

## Renderer Debug & Advanced Graphics Cvars
- `r_AmbientLightScale [0.0-4.0]`: Scales ambient lighting contribution on lit surfaces and models (default `0.5`).
- `r_BorderTexture [path]`: Default border texture path (stored/queryable; default `Detail/darkgrn`).
- `r_CompressTextures [0|1]`: Toggles compressed texture usage (default `1`, persists to `Shine.toml`).
- `r_CoronaFade [float >= 0]`: Fade rate multiplier for light corona sprites (default `8`).
- `r_Coronas [0|1]`: Enables or disables light corona flare sprites (default `1`, persists to `Shine.toml`).
- `r_CurveLodBias [float > 0]`: Overrides curved-surface LOD error threshold numerator (default `150`).
- `r_Curves [0|1]`: Enables or disables rendering curved patch surfaces (default `1`).
- `r_CurveSubdivisions [1|2|4|6]`: Sets curved-surface tessellation detail (`1` = Ultra, `2` = High, `4` = Medium, `6` = Low; default `4`, persists to `Shine.toml`).
- `r_Custom_Offs_Viewmodel [0|1]`: Bypasses automatic FOV-based viewmodel drop so `v_Gun_*` offsets apply directly (default `0`).
- `r_DetailDefault [path]`: Default detail texture path (stored/queryable; default `Detail/dirty`).
- `r_DetailDistance [float >= 1]`: Maximum distance at which detail textures blend onto world surfaces (default `200`).
- `r_DetailNums [0-8]`: Number of detail-texture blend layers drawn on surfaces (default `2`).
- `r_DetailScale [float >= 0.1]`: UV tiling scale for surface detail textures (default `8`).
- `r_DetailTextures [0|1]`: Enables or disables detail texture overlays (default `0`, persists to `Shine.toml`).
- `r_DirectLightScale [0.0-4.0]`: Scales direct lighting contribution on lit surfaces and models (default `1`).
- `r_DrawObjects [0|1]`: Enables or disables rendering world props, pickups, players, bots, projectiles, and demo entities (default `1`).
- `r_DrawWorld [0|1]`: Enables or disables drawing world BSP geometry (default `1`).
- `r_DynamicLights [0|1]`: Enables or disables dynamic point lights (default `1`, persists to `Shine.toml`).
- `r_FacePlaneCull [0|1]`: Enables or disables surface face culling (default `1`).
- `r_FogNoTess [0|1]`: Disables high-quality fog tessellation when set to `1` (default `1`, persists to `Shine.toml`).
- `r_FullBright [0|1]`: Disables lightmap shading so surfaces draw at full brightness (default `0`).
- `r_Hand [0|1]`: Shows (`1`) or hides (`0`) the first-person weapon viewmodel (default `1`, persists to `Shine.toml`).
- `r_HWLights [0|1]`: Enables or disables hardware lighting path for models (default `1`, persists to `Shine.toml`).
- `r_Intensity [0.5-4.0]`: Multiplies display gamma brightness when different from `1` (clamped to `0.5–4.0`; default `1`).
- `r_LightMap [0|1]`: Renders lightmaps directly over untextured white world surfaces when set to `1` (default `0`).
- `r_LockPVS [0|1]`: Freezes the current potentially visible set for debugging visibility culling (default `0`).
- `r_LogUsedTextures [0|1]`: Prints loaded texture count and up to 20 texture names to the console when set to `1` (default `0`).
- `r_MapOverbrightBits [0-15]`: Lightmap overbright shift applied on map load (default `2`, persists to `Shine.toml`).
- `r_MeshModelLodBias [float >= 1]`: Distance bias controlling static mesh (`.smm`) LOD transitions (default `250`).
- `r_MotModelLodBias [float >= 1]`: Animated model LOD distance bias (`RenderOptions::mot_model_lod_bias`, stored/passed to renderer; default `250`).
- `r_MotModelNoDeform [0|1]`: Skips skeletal bone posing for bot models when set to `1` (default `0`).
- `r_NoBindTextures [0|1]`: Skips binding diffuse textures for render debugging (default `0`).
- `r_NoCull [0|1]`: Disables face/frustum culling for render debugging (default `0`).
- `r_NoDraw [0|1]`: Skips rendering the 3D scene when set to `1` (default `0`).
- `r_NoFog [0|1]`: Disables world fog rendering when set to `1` (default `0`, persists to `Shine.toml`).
- `r_NoLightCalc [0|1]`: Disables dynamic model lighting calculations when set to `1` (default `0`, persists to `Shine.toml`).
- `r_NoLightStyles [0|1]`: Disables animated/flickering light styles when set to `1` (default `0`, persists to `Shine.toml`).
- `r_NoLightStylesFlare [0|1]`: Disables light-style-driven flare modulation when set to `1` (default `0`).
- `r_NoMeshModel [0|1]`: Hides static mesh (`.smm`) props when set to `1` (default `0`).
- `r_NoMotModel [0|1]`: Hides animated SMD models (players, corpses, bots, viewmodel, demo entities) when set to `1` (default `0`).
- `r_NoParticles [0|1]`: Disables particle effect rendering when set to `1` (default `0`, persists to `Shine.toml`).
- `r_NoPortals [0|1]`: Disables mirror and portal rendering when set to `1` (default `0`, persists to `Shine.toml`).
- `r_NormalsLength [float >= 0]`: Length of debug normal lines drawn by `r_ShowNormals` (default `10`).
- `r_NoVis [0|1]`: Disables PVS visibility culling so all leaves are considered visible (default `0`).
- `r_OverbrightBits [0-4]`: Overbright bit shift setting (stored/queryable; default `1`).
- `r_PortalsRecursive [0|1]`: Allows portals/mirrors to render recursively through other portals (default `0`).
- `r_Shadows [0|1]`: Enables or disables enhanced stencil/projected shadows (default `0`, persists to `Shine.toml`).
- `r_Shininess [float >= 0]`: Specular shininess exponent (`RenderOptions::shininess`, stored/passed to renderer; default `15`).
- `r_ShowLightInfo [0|1]`: Draws a live ambient/direct light sample overlay at the camera position (default `0`).
- `r_ShowLines [0|1]`: Draws wireframe overlay edges on world geometry (default `0`).
- `r_ShowNormals [0|1]`: Draws vertex/surface normal debug lines (default `0`).
- `r_SimpleMipmaps [0|1]`: Uses simple lower-quality mipmap filtering when set to `1` (default `1`, persists to `Shine.toml`).
- `r_SkyAlways [0|1]`: Always renders the sky pass regardless of visible sky faces (default `0`).
- `r_SkyColor [color]`: Sets sky clear color by name (`Black`, `White`, `Red`, `Green`, `Blue`, `Yellow`, `Cyan`, `Magenta`, `Gray`), `#RRGGBB`, or `r g b` (default `Black`).
- `r_SkyCull [0|1]`: Enables or disables frustum culling on skybox faces (default `1`).
- `r_SkyFlat [0|1]`: Draws a flat untextured sky when set to `1` (default `0`, persists to `Shine.toml`).
- `r_SkyQuality [0|1]`: Selects high (`1`) or low (`0`) skybox quality (default `1`, persists to `Shine.toml`).
- `r_SkyRendType [0|1]`: Selects sky rendering geometry mode (default `1`).
- `r_SmoothDlights [0|1]`: Enables smooth falloff for dynamic lights (default `0`).
- `r_SunFlares [0|1]`: Enables or disables sun lens flare effects (default `1`, persists to `Shine.toml`).
- `r_Terrains [0|1]`: Terrain rendering toggle (`RenderOptions::terrains`, stored/passed to renderer; default `1`).
- `r_TexProcedures [0|1]`: Enables or disables animated procedural textures (default `1`, persists to `Shine.toml`).
- `r_TexResolution [0|1]`: Selects full (`1`) or half (`0`) texture resolution (default `1`, persists to `Shine.toml`).
- `r_Texture_Filter_Anisotropic [0|1]`: Enables or disables anisotropic texture filtering and reapplies live filters (default `0`, persists to `Shine.toml`).
- `r_Trees [0|1]`: Enables or disables tree/foliage prop rendering (default `1`, persists to `Shine.toml`).
- `r_TwoPartFog [0|1]`: Enables two-part fog rendering mode (default `0`).
- `r_UseBumpmap [0|1]`: Enables or disables DOT3 bump-mapping shader/pass (default `0`, persists to `Shine.toml`).
- `r_VertexLight [0|1]`: Disables lightmaps when set to `1` so surfaces use vertex/unlit shading (default `0`).
- `r_WaveScale [float >= 0]`: Amplitude multiplier for water/liquid surface vertex waves (default `1`).
- `r_ZFar [float > r_ZNear]`: Far clip-plane distance for the 3D camera projection (default `8192`).
- `r_ZNear [0.1..r_ZFar-1]`: Near clip-plane distance for the 3D camera projection (default `4`).

---

## Original Engine CVars (`ShineEng.dll` — 329 CVars)

Verified against both static `ConsoleVariableRegister` (`0x10125bb0`) call sites in `Bin/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`) and live OG `Shine.exe` Wine/GDB walks of `g_pRegisteredCvarListLink1` (`0x103a98d4`) and `g_command_list_head` (`0x10348f08`) under both `RendOGL.dll` (`94` commands, `429` live cvars with `NoSound=1`) and `RendD3D8.dll` (`94` commands, `407` live cvars with `NoSound=1`). The remaining `31` audio-backend cvars (`a3d_*`, `ds3d_*`, `ds_*`, `swave_*`) are registered when sound is enabled. All 329 entries are typed as `ShineConsoleVariable` and named `g_cvar_<name>` in Ghidra (omitting the duplicate `g_` prefix on the 6 `g_*` cvars).

Note: `Data/Scripts/*.scr` overrides several weapon/tactical defaults per game mode (for example `w_hyperblaster_damage` is `8` in DLL, `17` in Arcade `.scr`, `75` in Tactical `.scr`).


### Weapons & Projectiles (`w_*`)

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `w_blaster_speed` | `0x10176cc0` | `1400` | `0x0` |
| `w_grenade_damage` | `0x10176d28` | `120` | `0x0` |
| `w_grenade_damage_radius` | `0x10176d50` | `120` | `0x0` |
| `w_grenade_delay` | `0x10176dc8` | `2.2` | `0x0` |
| `w_grenade_size` | `0x10176d78` | `8` | `0x0` |
| `w_grenade_speed` | `0x10176da0` | `700` | `0x0` |
| `w_hyperblaster_damage` | `0x10190718` | `8` | `0x0` |
| `w_hyperblaster_kick` | `0x10190740` | `4` | `0x0` |
| `w_lead_dist_factor` | `0x101907b8` | `2` | `0x0` |
| `w_machinegun_damage` | `0x10190498` | `8` | `0x0` |
| `w_machinegun_hspread` | `0x101904e8` | `350` | `0x0` |
| `w_machinegun_kick` | `0x101904c0` | `8` | `0x0` |
| `w_machinegun_vspread` | `0x10190510` | `350` | `0x0` |
| `w_max_lead_dist` | `0x10190790` | `1800` | `0x0` |
| `w_missile_damage` | `0x10176eb8` | `90` | `0x0` |
| `w_missile_damage_radius` | `0x10176ee0` | `120` | `0x0` |
| `w_missile_size` | `0x10176f08` | `4` | `0x0` |
| `w_missile_speed` | `0x10176f30` | `950` | `0x0` |
| `w_pistol_damage` | `0x10190678` | `8` | `0x0` |
| `w_pistol_hspread` | `0x101906c8` | `600` | `0x0` |
| `w_pistol_kick` | `0x101906a0` | `8` | `0x0` |
| `w_pistol_vspread` | `0x101906f0` | `600` | `0x0` |
| `w_rifle_damage` | `0x10190600` | `65` | `0x0` |
| `w_rifle_delay` | `0x10190650` | `2.12` | `0x0` |
| `w_rifle_kick` | `0x10190628` | `20` | `0x0` |
| `w_run_spread` | `0x101907e0` | `0` | `0x0` |
| `w_shotgun_damage` | `0x10190538` | `6` | `0x0` |
| `w_shotgun_hspread` | `0x101905b0` | `500` | `0x0` |
| `w_shotgun_kick` | `0x10190560` | `8` | `0x0` |
| `w_shotgun_nlead` | `0x10190588` | `12` | `0x0` |
| `w_shotgun_vspread` | `0x101905d8` | `500` | `0x0` |
| `w_sonic_gamma_of_wind` | `0x101775e0` | `0.95` | `0x0` |
| `w_sonic_life_time` | `0x10177608` | `3` | `0x0` |
| `w_sonic_shot_size` | `0x10190768` | `20` | `0x0` |
| `w_soniccloudmaxdamage` | `0x101776a8` | `50` | `0x0` |
| `w_sonicdamagecloudradius` | `0x10177680` | `160` | `0x0` |
| `w_sonicinitdamageradius` | `0x10177518` | `256` | `0x0` |
| `w_sonicmaxdamage` | `0x101774f0` | `20` | `0x0` |
| `w_sonicmaxquakeamplitude` | `0x10177540` | `500` | `0x0` |
| `w_sonicmaxshockwavedamage` | `0x10177658` | `150` | `0x0` |
| `w_sonicmaxwindspeed` | `0x10177630` | `2000` | `0x0` |
| `w_sonicpreparebuhhhtime` | `0x101775b8` | `0.7` | `0x0` |
| `w_sonicquake_h_waveamplitude` | `0x10177590` | `0.8` | `0x0` |
| `w_sonicquakewavelength` | `0x10177568` | `256` | `0x0` |
| `w_ssonic_speed` | `0x10177008` | `500` | `0x0` |
| `w_volume_buhh_write_debud_tga` | `0x101776d0` | `0` | `0x0` |

### Tactical Mode & Bots (`tct_*`, `bot_*`)

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `bot_damage_factor` | `0x10188900` | `1` | `0x0` |
| `tct_buhhh_kick_factor` | `0x10188838` | `0.5` | `0x0` |
| `tct_critical_piersing` | `0x10188770` | `20` | `0x0` |
| `tct_drop_of_blood` | `0x101887e8` | `1` | `0x0` |
| `tct_healthitem_in_tactical` | `0x101888d8` | `0` | `0x0` |
| `tct_knockback_factor` | `0x10188860` | `1.0` | `0x0` |
| `tct_max_leg_damage` | `0x10188a50` | `100` | `0x0` |
| `tct_max_organ_damage` | `0x10188888` | `100` | `0x0` |
| `tct_max_organ_piersing` | `0x101888b0` | `100` | `0x0` |
| `tct_medipack_damage_factor` | `0x10177b80` | `0.2` | `0x0` |
| `tct_medipack_piersing_factor` | `0x10177b58` | `0.1` | `0x0` |
| `tct_medipack_power` | `0x10177b30` | `100` | `0x0` |
| `tct_min_jump_speed` | `0x10188a78` | `120` | `0x0` |
| `tct_min_leg_damage` | `0x10188a28` | `30` | `0x0` |
| `tct_piersing_damage` | `0x10188798` | `1` | `0x0` |
| `tct_piersing_factor` | `0x101887c0` | `0.03` | `0x0` |
| `tct_self_radius_damage_factor` | `0x10188810` | `0.5` | `0x0` |

### Item Respawn (`i_*`)

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `i_Respawn_Ammo` | `0x10189ac8` | `30` | `0x0` |
| `i_Respawn_Armor` | `0x10189a50` | `20` | `0x0` |
| `i_Respawn_Health` | `0x10189aa0` | `30` | `0x0` |
| `i_Respawn_Holdable` | `0x10189af0` | `60` | `0x0` |
| `i_Respawn_MediPack` | `0x10189b40` | `30` | `0x0` |
| `i_Respawn_Megalealth` | `0x10189b18` | `120` | `0x0` |
| `i_Respawn_PowerUp` | `0x10189b68` | `120` | `0x0` |
| `i_Respawn_RLauncher` | `0x10189bb8` | `10` | `0x0` |
| `i_Respawn_Sonic` | `0x10189be0` | `90` | `0x0` |
| `i_Respawn_Weapon` | `0x10189b90` | `30` | `0x0` |
| `i_Team_Weapon` | `0x10189a78` | `30` | `0x0` |

### Server Rules & Physics (`sv_*`, `g_*`, `pl_*`)

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `g_allowPowerups` | `0x10173a48` | `1` | `0x1000` |
| `g_DefaultDoorBlockSound` | `0x10179428` | `` | `0x0` |
| `g_DefaultDoorRunSound` | `0x10179388` | `elevator/fast_platf_go.wav` | `0x0` |
| `g_DefaultDoorStaiSound` | `0x10179400` | `` | `0x0` |
| `g_DefaultDoorStartSound` | `0x101793b0` | `elevator/fast_platf_start.wav` | `0x0` |
| `g_DefaultDoorStopSound` | `0x101793d8` | `elevator/fast_platf_end.wav` | `0x0` |
| `g_dropableItems` | `0x10173a20` | `1` | `0x1000` |
| `g_fallingDamage` | `0x101739d0` | `1` | `0x1000` |
| `g_forceRespawn` | `0x10173980` | `0` | `0x1000` |
| `g_friendlyFire` | `0x10173958` | `1` | `0x1000` |
| `g_sameMap` | `0x101739f8` | `0` | `0x1000` |
| `g_usedefaultMGMsounds` | `0x1017a0a8` | `1` | `0x0` |
| `g_weaponsStay` | `0x101739a8` | `0` | `0x1000` |
| `pl_Accelerate` | `0x10191730` | `10` | `0x4` |
| `pl_AirAccelerate` | `0x10191758` | `2` | `0x4` |
| `pl_DuckScale` | `0x10191640` | `0.25` | `0x4` |
| `pl_FlightFriction` | `0x101915f0` | `3` | `0x4` |
| `pl_FlyAccelerate` | `0x101917a8` | `8` | `0x4` |
| `pl_Friction` | `0x101915a0` | `6` | `0x4` |
| `pl_jump_speed` | `0x10191460` | `300` | `0x0` |
| `pl_ladder_h_deccel` | `0x10191708` | `150` | `0x4` |
| `pl_maxairspeed` | `0x10191488` | `320` | `0x0` |
| `pl_maxladder_h_speed` | `0x101916e0` | `50` | `0x4` |
| `pl_maxladderspeed` | `0x101916b8` | `250` | `0x4` |
| `pl_maxspeed` | `0x101914b0` | `320` | `0x0` |
| `pl_smooth_move` | `0x101917d0` | `1` | `0x4` |
| `pl_StopSpeed` | `0x10191618` | `100` | `0x4` |
| `pl_SwimScale` | `0x10191668` | `0.5` | `0x4` |
| `pl_WadeScale` | `0x10191690` | `0.7` | `0x4` |
| `pl_WaterAccelerate` | `0x10191780` | `4` | `0x4` |
| `pl_WaterFriction` | `0x101915c8` | `1` | `0x4` |
| `pl_waterjump_factor` | `0x101917f8` | `0.1` | `0x0` |
| `sv_DomPoints` | `0x10173930` | `0` | `0x1244` |
| `sv_ambient_volume` | `0x1019ad10` | `0.5` | `0x10` |
| `sv_DomStat` | `0x10173908` | `0` | `0x1244` |
| `sv_floor_stopvelocity` | `0x101734b0` | `100` | `0x0` |
| `sv_GameType` | `0x101737f0` | `DM` | `0x40` |
| `sv_gravity` | `0x10173410` | `800` | `0x204` |
| `sv_Inactivity` | `0x101735d0` | `0` | `0x0` |
| `sv_laddercontrol` | `0x10173488` | `0.33` | `0x0` |
| `sv_loadtimeout` | `0x10174780` | `300` | `0x0` |
| `sv_maxRate` | `0x10174730` | `0` | `0x0` |
| `sv_maxvelocity` | `0x101733e8` | `2000` | `0x0` |
| `sv_NoPhysics` | `0x10174708` | `0` | `0x0` |
| `sv_nostep` | `0x10173460` | `0` | `0x0` |
| `sv_numplayers` | `0x101746e0` | `2` | `0x0` |
| `sv_PrecacheModels` | `0x101747d0` | `1` | `0x0` |
| `sv_RuleModGame` | `0x10173890` | `Arcade` | `0x40` |
| `sv_RuleProfile` | `0x10173818` | `Custom` | `0x40` |
| `sv_RuleTask` | `0x10173840` | `None` | `0x40` |
| `sv_RuleTaskNum` | `0x10173868` | `0` | `0x0` |
| `sv_ScoreBlue` | `0x101738b8` | `0` | `0x1244` |
| `sv_ScoreRed` | `0x101738e0` | `0` | `0x1244` |
| `sv_Speed` | `0x10173438` | `320` | `0x0` |
| `sv_timeout` | `0x10174758` | `200` | `0x0` |
| `sv_weaponstay` | `0x101747a8` | `0` | `0x0` |

### Client Game & View (`cg_*`, `cl_*`, `v_*`, `scr_*`)

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `cg_Blood` | `0x1016da48` | `1` | `0x0` |
| `cg_BrassTrail` | `0x10169e98` | `1` | `0x1000` |
| `cg_cartridgeCaseTime` | `0x1016e118` | `3.5` | `0x1000` |
| `cg_ErrorDecay` | `0x1016db60` | `0.1` | `0x0` |
| `cg_Gibs` | `0x1016da70` | `1` | `0x0` |
| `cg_IconItems` | `0x1016a5a0` | `0` | `0x1000` |
| `cg_MarkTime` | `0x1016a690` | `200` | `0x0` |
| `cg_NoFootSteps` | `0x1016db38` | `0` | `0x0` |
| `cg_NoMarks` | `0x1016a6b8` | `0` | `0x0` |
| `cg_NoPredict` | `0x1016db88` | `0` | `0x0` |
| `cg_NoPredictItems` | `0x1016dbb0` | `0` | `0x8` |
| `cg_NoShadows` | `0x1016c7c0` | `0` | `0x1000` |
| `cg_NoSound` | `0x1016c3a8` | `0` | `0x0` |
| `cg_NoSplash` | `0x1016c798` | `0` | `0x1000` |
| `cg_NoStepSounds` | `0x1016c358` | `0` | `0x1000` |
| `cg_ShowEvents` | `0x10169fd8` | `0` | `0x0` |
| `cg_ShowInfo` | `0x1016c380` | `0` | `0x1000` |
| `cg_SmokeTrail` | `0x10169ec0` | `1` | `0x1000` |
| `cl_alwaysrun` | `0x1016eea8` | `0` | `0x1000` |
| `cl_anglespeedkey` | `0x1016ef48` | `1.5` | `0x1000` |
| `cl_AutoSwitch` | `0x1016e6f8` | `0` | `0x1008` |
| `cl_backspeed` | `0x1016ee58` | `80` | `0x1000` |
| `cl_Color` | `0x1016e6a8` | `0` | `0x1000` |
| `cl_Console` | `0x1016e7c0` | `0` | `0x1008` |
| `cl_CrosshaireSize` | `0x1016e770` | `0` | `0x1000` |
| `cl_CrosshaireType` | `0x1016e748` | `1` | `0x1000` |
| `cl_forwardspeed` | `0x1016ee30` | `80` | `0x1000` |
| `cl_IdentityTarget` | `0x1016e720` | `1` | `0x1000` |
| `cl_MaxPackets` | `0x1016e810` | `30` | `0x0` |
| `cl_Menu` | `0x1016e798` | `0` | `0x1008` |
| `cl_Model` | `0x1016e6d0` | `players/soldier` | `0x1008` |
| `cl_movespeedkey` | `0x1016eed0` | `2.0` | `0x1000` |
| `cl_Name` | `0x1016e680` | `player` | `0x1000` |
| `cl_PacketDup` | `0x1016e888` | `1` | `0x0` |
| `cl_pitchspeed` | `0x1016ef20` | `150` | `0x1000` |
| `cl_ShowNet` | `0x1016e7e8` | `0` | `0x0` |
| `cl_sidespeed` | `0x1016ee80` | `100` | `0x1000` |
| `cl_Stereo_Separation` | `0x1016e8b0` | `0` | `0x0` |
| `cl_TimeNudge` | `0x1016e838` | `0` | `0x1000` |
| `cl_TimeOut` | `0x1016e860` | `180` | `0x1000` |
| `cl_upspeed` | `0x1016ee08` | `80` | `0x1000` |
| `cl_yawspeed` | `0x1016eef8` | `140` | `0x1000` |
| `scr_centertime` | `0x10172948` | `10` | `0x0` |
| `scr_drawfps` | `0x10172a10` | `0` | `0x1000` |
| `scr_drawinterface` | `0x101729c0` | `1` | `0x1000` |
| `scr_GraphFrameTime` | `0x10172a60` | `0` | `0x0` |
| `scr_GraphNet` | `0x10172a88` | `0` | `0x0` |
| `scr_GraphNetScale` | `0x10172ab0` | `1000` | `0x0` |
| `scr_GraphVelocity` | `0x10172a38` | `0` | `0x0` |
| `scr_printrenderstatus` | `0x101729e8` | `0` | `0x0` |
| `scr_printspeed` | `0x10172998` | `8` | `0x0` |
| `scr_showpause` | `0x10172970` | `1` | `0x1000` |
| `v_BobPitch` | `0x1016de80` | `0.002` | `0x1000` |
| `v_BobRoll` | `0x1016dea8` | `0.002` | `0x1000` |
| `v_BobUp` | `0x1016ded0` | `0.005` | `0x1000` |
| `v_DrawGun` | `0x1016dd18` | `1` | `0x1000` |
| `v_fov` | `0x1016dd68` | `90` | `0x1000` |
| `v_Gun_X` | `0x1016ddb8` | `0` | `0x1000` |
| `v_Gun_Y` | `0x1016dde0` | `0` | `0x1000` |
| `v_Gun_Z` | `0x1016de08` | `0` | `0x1000` |
| `v_mViewKolbasa_a_deccel` | `0x1016df70` | `4.95` | `0x1000` |
| `v_mViewKolbasa_aconst_deccel` | `0x1016df48` | `0.0002` | `0x1000` |
| `v_mViewKolbasa_aphases_accel` | `0x1016def8` | `0.7` | `0x1000` |
| `v_mViewKolbasa_avel_accel` | `0x1016df20` | `4.0` | `0x1000` |
| `v_RunPitch` | `0x1016de30` | `0.002` | `0x1000` |
| `v_RunRoll` | `0x1016de58` | `0.005` | `0x1000` |
| `v_ThirdPerson` | `0x1016dca0` | `0` | `0x1000` |
| `v_ThirdPersonAngle` | `0x1016dcc8` | `0` | `0x1000` |
| `v_ThirdPersonRange` | `0x1016dcf0` | `50` | `0x1000` |
| `v_writeavi` | `0x1016dd40` | `0` | `0x0` |
| `v_zoomfov` | `0x1016dd90` | `22` | `0x1000` |

### Audio (`s_*`, `ds_*`, `ds3d_*`, `a3d_*`, `swave_*`)

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `a3d_Bloat` | `0x10196398` | `2` | `0x0` |
| `a3d_Distance` | `0x101963c0` | `100` | `0x0` |
| `a3d_DopplerFactor` | `0x101962a8` | `1` | `0x0` |
| `a3d_FogEq` | `0x10196550` | `0.8` | `0x0` |
| `a3d_Geometry` | `0x101963e8` | `1` | `0x0` |
| `a3d_HardwareOnly` | `0x101965a0` | `1` | `0x0` |
| `a3d_MaxDistance` | `0x10196528` | `1000` | `0x0` |
| `a3d_MinDistance` | `0x10196500` | `3` | `0x0` |
| `a3d_NumPolys` | `0x10196410` | `400` | `0x0` |
| `a3d_Occ_Eq` | `0x101964d8` | `1` | `0x0` |
| `a3d_OccFactor` | `0x101964b0` | `0.25` | `0x0` |
| `a3d_PolyKeep` | `0x10196460` | `100000` | `0x0` |
| `a3d_PolyReflectSize` | `0x10196488` | `1000` | `0x0` |
| `a3d_PolySize` | `0x10196438` | `1000` | `0x0` |
| `a3d_RefDelay` | `0x10196348` | `2` | `0x0` |
| `a3d_RefGain` | `0x10196370` | `0.4` | `0x0` |
| `a3d_RollOffFactor` | `0x101962d0` | `1` | `0x0` |
| `a3d_UseOcclusions` | `0x10196320` | `1` | `0x0` |
| `a3d_UseReflections` | `0x101962f8` | `1` | `0x0` |
| `a3d_WaterEq` | `0x10196578` | `0.2` | `0x0` |
| `ds3d_DistanceFactor` | `0x10194870` | `0.5` | `0x0` |
| `ds3d_DopplerFactor` | `0x10194848` | `1` | `0x0` |
| `ds3d_EAXEnvironment` | `0x10194910` | `1` | `0x0` |
| `ds3d_MaxDistance` | `0x101948e8` | `1000` | `0x0` |
| `ds3d_MinDistance` | `0x101948c0` | `400` | `0x0` |
| `ds3d_RolloffFactor` | `0x10194898` | `1` | `0x0` |
| `ds3d_UseEAX` | `0x10194938` | `1` | `0x20` |
| `ds_MixAhead` | `0x10194340` | `0.1` | `0x0` |
| `ds_OnlyHW` | `0x10194390` | `1` | `0x0` |
| `ds_PrimaryBuffer` | `0x10194368` | `1` | `0x0` |
| `s_Bits` | `0x10172d40` | `16` | `0x0` |
| `s_CDVolume` | `0x10172de0` | `1` | `0x0` |
| `s_Channels` | `0x10172e30` | `32` | `0x0` |
| `s_Frequency` | `0x10172cf0` | `22050` | `0x0` |
| `s_MusBits` | `0x10172d68` | `16` | `0x0` |
| `s_MusFrequency` | `0x10172d18` | `22050` | `0x0` |
| `s_MusVolume` | `0x10172db8` | `0.8` | `0x0` |
| `s_NoMusic` | `0x10172cc8` | `0` | `0x0` |
| `s_NoSound` | `0x10172ca0` | `0` | `0x0` |
| `s_SfxVolume` | `0x10172d90` | `0.8` | `0x0` |
| `s_StereoMusic` | `0x10172e58` | `1` | `0x0` |
| `swave_MixAhead` | `0x10192ed0` | `0.1` | `0x0` |

### Input & VR (`in_*`, `joy_*`, `vr_*`, `VirtuSphere*`, `m_*`)

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `in_InitJoystick` | `0x10193560` | `1` | `0x0` |
| `in_initmouse` | `0x101930c8` | `1` | `0x0` |
| `joy_Advanced` | `0x101935d8` | `0` | `0x0` |
| `joy_advaxisr` | `0x10193678` | `0` | `0x0` |
| `joy_advaxisu` | `0x101936a0` | `0` | `0x0` |
| `joy_advaxisv` | `0x101936c8` | `0` | `0x0` |
| `joy_advaxisx` | `0x10193600` | `0` | `0x0` |
| `joy_advaxisy` | `0x10193628` | `0` | `0x0` |
| `joy_advaxisz` | `0x10193650` | `0` | `0x0` |
| `joy_ForwardSensitivity` | `0x10193790` | `1.0` | `0x0` |
| `joy_ForwardThreshold` | `0x101936f0` | `0.15` | `0x0` |
| `joy_Name` | `0x10193588` | `joystick` | `0x0` |
| `joy_Pitch` | `0x101935b0` | `1` | `0x0` |
| `joy_PitchSensitivity` | `0x101937e0` | `1.0` | `0x0` |
| `joy_PitchThreshold` | `0x10193740` | `0.15` | `0x0` |
| `joy_SideSensitivity` | `0x101937b8` | `-1.0` | `0x0` |
| `joy_SideThreshold` | `0x10193718` | `0.15` | `0x0` |
| `joy_wwhack1` | `0x10193830` | `0` | `0x0` |
| `joy_wwhack2` | `0x10193858` | `0` | `0x0` |
| `joy_YawSensitivity` | `0x10193808` | `-1.0` | `0x0` |
| `m_filter` | `0x101930f0` | `0` | `0x0` |
| `VirtuSphere` | `0x10191528` | `0` | `0x0` |
| `VirtuSphere_go_forward` | `0x10191578` | `0` | `0x0` |
| `VirtuSphere_smooth_move` | `0x10191550` | `1` | `0x0` |
| `vr_InitTracker` | `0x10193b50` | `0` | `0x0` |
| `vr_tracker_dll_name` | `0x10193ba0` | `Interrack` | `0x0` |
| `vr_tracker_head_port_name` | `0x10193bf0` | `COM1` | `0x0` |
| `vr_tracker_server_name` | `0x10193bc8` | `InterSrv` | `0x0` |
| `vr_tracker_weapon_port_name` | `0x10193c18` | `COM2` | `0x0` |
| `vr_WeaponTracker` | `0x10193b78` | `0` | `0x0` |

### AI Debug (`ai_*`)

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `ai_accuracy_correct` | `0x1017d0d8` | `0` | `0x0` |
| `ai_besttrace` | `0x10186128` | `1` | `0x0` |
| `ai_create_debug_markers` | `0x1017d100` | `0` | `0x0` |
| `ai_create_MGM_links` | `0x1017d1a0` | `0` | `0x0` |
| `ai_event_logout` | `0x1017d128` | `1` | `0x0` |
| `ai_fasttrace` | `0x1017d240` | `1` | `0x0` |
| `ai_objective_logout` | `0x1017d178` | `1` | `0x0` |
| `ai_ophistory` | `0x1017d218` | `0` | `0x0` |
| `ai_sentence_logout` | `0x1017d150` | `1` | `0x0` |
| `ai_trace_stats` | `0x1017d088` | `0` | `0x0` |
| `ai_write_bot_errors` | `0x1017d1f0` | `0` | `0x0` |
| `ai_write_bot_log` | `0x1017d0b0` | `0` | `0x0` |
| `ai_write_bot_output` | `0x1017d1c8` | `0` | `0x0` |

### Network, Match, Console & Video

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `bodyque_time` | `0x10188aa0` | `10` | `0x0` |
| `CaptureLimit` | `0x10197210` | `0` | `0x4` |
| `con_Enable` | `0x10198dc0` | `0` | `0x0` |
| `con_predict` | `0x10198d70` | `2` | `0x0` |
| `con_ScreenStatFont` | `0x10198d98` | `0` | `0x0` |
| `Developer` | `0x10197328` | `0` | `0x0` |
| `FilterTime` | `0x101970f8` | `0` | `0x0` |
| `fov` | `0x10172920` | `90` | `0x1000` |
| `fpu_precision` | `0x10197198` | `1` | `0x0` |
| `FragLimit` | `0x101971e8` | `0` | `0x4` |
| `hostname` | `0x10168798` | `UNNAMED` | `0x0` |
| `Intro_played` | `0x101973f0` | `0` | `0x0` |
| `Log` | `0x10197120` | `0` | `0x0` |
| `map_noareas` | `0x10192398` | `0` | `0x1000` |
| `maxFPS` | `0x101971c0` | `90` | `0x0` |
| `net_crypt` | `0x10168810` | `1` | `0x888` |
| `net_publishmystatus` | `0x101687e8` | `1` | `0x0` |
| `net_showObjsEfficiency` | `0x101687c0` | `0` | `0x0` |
| `new_game_test` | `0x10188ac8` | `0` | `0x0` |
| `NoExit` | `0x10197300` | `0` | `0x0` |
| `Pausable` | `0x10197378` | `1` | `0x0` |
| `PointsOfVictory` | `0x10197288` | `100` | `0x4` |
| `Rate` | `0x101972b0` | `3000` | `0x8` |
| `registered` | `0x10191be0` | `0` | `0x0` |
| `ShowActivate` | `0x10197148` | `0` | `0x0` |
| `ShowTrace` | `0x10197170` | `0` | `0x0` |
| `Skill` | `0x10197350` | `1` | `0x0` |
| `Snaps` | `0x101972d8` | `20` | `0x8` |
| `TeamPlay` | `0x10197260` | `0` | `0x0` |
| `temp1` | `0x101973a0` | `0` | `0x0` |
| `TimeLimit` | `0x10197238` | `0` | `0x4` |
| `vid_AlphaDepth` | `0x10199558` | `8` | `0x20` |
| `vid_ColorDepth` | `0x10199530` | `16` | `0x0` |
| `vid_FullScreen` | `0x101995d0` | `0` | `0x0` |
| `vid_Gamma` | `0x10199468` | `1.2` | `0x0` |
| `vid_Height` | `0x10199508` | `480` | `0x0` |
| `vid_StencilDepth` | `0x101995a8` | `4` | `0x20` |
| `vid_Width` | `0x101994e0` | `640` | `0x0` |
| `vid_XPos` | `0x10199490` | `0` | `0x0` |
| `vid_YPos` | `0x101994b8` | `0` | `0x0` |
| `vid_ZDepth` | `0x10199580` | `16` | `0x20` |
| `viewsize` | `0x101728f8` | `100` | `0x1000` |
| `write_orgs` | `0x101973c8` | `0` | `0x0` |

---

## Original Renderer CVars (`RendOGL.dll` & `RendD3D8.dll` — 82 Shared CVars)

Extracted from `0x200a4358..0x200a5028` in `Bin/RendOGL.dll` (SHA-256 `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`). `RendD3D8.dll` registers the exact same 82 `r_*` cvars with identical names, defaults, and static flags (verified live under both backends). All 82 entries are typed as `ShineConsoleVariable` and named `g_cvar_<name>` in both `RendOGL.dll` and `RendD3D8.dll` Ghidra databases.

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `r_AmbientLightScale` | `0x200a44e8` | `0.5` | `0x0` |
| `r_BorderTexture` | `0x200a4650` | `Detail/darkgrn` | `0x0` |
| `r_CompressTextures` | `0x200a4740` | `1` | `0x10` |
| `r_CoronaFade` | `0x200a4d30` | `8` | `0x0` |
| `r_Coronas` | `0x200a4d08` | `1` | `0x0` |
| `r_CurveLodBias` | `0x200a4ee8` | `150` | `0x0` |
| `r_Curves` | `0x200a4998` | `1` | `0x0` |
| `r_CurveSubdivisions` | `0x200a4ec0` | `4` | `0x10` |
| `r_Custom_Offs_Viewmodel` | `0x200a4e48` | `0` | `0x0` |
| `r_DetailDefault` | `0x200a4b28` | `Detail/dirty` | `0x10` |
| `r_DetailDistance` | `0x200a4b00` | `200` | `0x0` |
| `r_DetailNums` | `0x200a4ad8` | `2` | `0x0` |
| `r_DetailScale` | `0x200a4ab0` | `8` | `0x0` |
| `r_DetailTextures` | `0x200a4a88` | `0` | `0x0` |
| `r_DirectLightScale` | `0x200a4510` | `1` | `0x0` |
| `r_displayRefresh` | `0x200a4830` | `0` | `0x20` |
| `r_DrawObjects` | `0x200a4470` | `1` | `0x0` |
| `r_DrawWorld` | `0x200a4420` | `1` | `0x0` |
| `r_DynamicLights` | `0x200a4a60` | `1` | `0x0` |
| `r_FacePlaneCull` | `0x200a4f88` | `1` | `0x0` |
| `r_FogNoTess` | `0x200a48d0` | `1` | `0x10` |
| `r_FullBright` | `0x200a4448` | `0` | `0x10` |
| `r_Hand` | `0x200a4358` | `1` | `0x0` |
| `r_HWLights` | `0x200a4718` | `1` | `0x0` |
| `r_Intensity` | `0x200a4380` | `1` | `0x0` |
| `r_LightMap` | `0x200a4a10` | `0` | `0x0` |
| `r_LockPVS` | `0x200a4f60` | `0` | `0x0` |
| `r_LogUsedTextures` | `0x200a49c0` | `0` | `0x0` |
| `r_MapOverbrightBits` | `0x200a4600` | `2` | `0x10` |
| `r_MeasureOverdraw` | `0x200a4fb0` | `0` | `0x0` |
| `r_MeshModelLodBias` | `0x200a4e70` | `250` | `0x0` |
| `r_MotModelLodBias` | `0x200a4df8` | `250` | `0x0` |
| `r_MotModelNoDeform` | `0x200a4da8` | `0` | `0x0` |
| `r_MotModelRenderType` | `0x200a4dd0` | `1` | `0x10` |
| `r_NoBindTextures` | `0x200a43d0` | `0` | `0x0` |
| `r_NoCull` | `0x200a43f8` | `0` | `0x0` |
| `r_NoDraw` | `0x200a47b8` | `0` | `0x0` |
| `r_NoFog` | `0x200a4880` | `0` | `0x10` |
| `r_NoHWgamma` | `0x200a4498` | `0` | `0x20` |
| `r_NoLightCalc` | `0x200a48a8` | `0` | `0x0` |
| `r_NoLightStyles` | `0x200a4588` | `0` | `0x0` |
| `r_NoLightStylesFlare` | `0x200a45b0` | `0` | `0x0` |
| `r_NoMeshModel` | `0x200a4e98` | `0` | `0x0` |
| `r_NoMotModel` | `0x200a4e20` | `0` | `0x0` |
| `r_NoParticles` | `0x200a48f8` | `0` | `0x0` |
| `r_NoPortals` | `0x200a4b50` | `0` | `0x0` |
| `r_NormalsLength` | `0x200a46c8` | `10` | `0x0` |
| `r_NoVis` | `0x200a43a8` | `0` | `0x0` |
| `r_OverbrightBits` | `0x200a4628` | `1` | `0x10` |
| `r_PalettedTextures` | `0x200a4768` | `1` | `0x20` |
| `r_PortalsRecursive` | `0x200a4b78` | `0` | `0x0` |
| `r_QuantizeDither` | `0x200a4fd8` | `0` | `0x10` |
| `r_RB_AlwaysColors` | `0x200a4790` | `1` | `0x10` |
| `r_Shadows` | `0x200a46f0` | `0` | `0x0` |
| `r_Shininess` | `0x200a4c90` | `15` | `0x0` |
| `r_ShowLightInfo` | `0x200a4538` | `0` | `0x0` |
| `r_ShowLines` | `0x200a4678` | `0` | `0x0` |
| `r_ShowNormals` | `0x200a46a0` | `0` | `0x0` |
| `r_SimpleMipmaps` | `0x200a4560` | `1` | `0x10` |
| `r_SkyAlways` | `0x200a4c40` | `0` | `0x0` |
| `r_SkyColor` | `0x200a4c18` | `Black` | `0x0` |
| `r_SkyCull` | `0x200a4c68` | `1` | `0x0` |
| `r_SkyFlat` | `0x200a4ba0` | `0` | `0x0` |
| `r_SkyQuality` | `0x200a4bf0` | `1` | `0x10` |
| `r_SkyRendType` | `0x200a4bc8` | `1` | `0x0` |
| `r_SmoothDlights` | `0x200a4a38` | `0` | `0x0` |
| `r_SunFlares` | `0x200a4d80` | `1` | `0x0` |
| `r_Terrains` | `0x200a4808` | `1` | `0x0` |
| `r_TexProcedures` | `0x200a4948` | `1` | `0x0` |
| `r_TexResampleType` | `0x200a49e8` | `0` | `0x10` |
| `r_TexResolution` | `0x200a4920` | `1` | `0x10` |
| `r_Texture_Filter_Anisotropic` | `0x200a5000` | `0` | `0x0` |
| `r_TextureBits` | `0x200a4970` | `0` | `0x10` |
| `r_Trees` | `0x200a4d58` | `1` | `0x0` |
| `r_TwoPartFog` | `0x200a4858` | `0` | `0x10` |
| `r_UseBumpmap` | `0x200a4cb8` | `0` | `0x10` |
| `r_UseHWEffectors` | `0x200a45d8` | `0` | `0x20` |
| `r_UseMultitexture` | `0x200a4ce0` | `1` | `0x10` |
| `r_VertexLight` | `0x200a44c0` | `0` | `0x20` |
| `r_WaveScale` | `0x200a47e0` | `1` | `0x0` |
| `r_ZFar` | `0x200a4f38` | `8192` | `0x0` |
| `r_ZNear` | `0x200a4f10` | `4` | `0x0` |

---

## Original OpenGL CVars (`RendOGL.dll` — 49 CVars)

Decoded from `OpenGLRegisterConfigurationVariables` (`0x20055e50`, descriptor
range `0x200a5e88..0x200a6608`) in `Bin/RendOGL.dll` (SHA-256
`24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`).
`ConsoleVariableRegister` (`0x10125bb0` in `ShineEng.dll`) splits the `gl_`
prefix to `[OpenGL]` in `Shine.ini`. For `gl_Log` usage, modes, and quirks, see
[WIN32-BRIDGE.md](WIN32-BRIDGE.md).

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `GL_3DFX_gamma_control` | `0x200a6248` | `1` | `0x20` |
| `gl_AllowSoftware` | `0x200a5e88` | `0` | `0x20` |
| `GL_ARB_multitexture` | `0x200a6298` | `1` | `0x20` |
| `GL_ARB_pbuffer` | `0x200a62c0` | `1` | `0x20` |
| `GL_ARB_pixel_format` | `0x200a62e8` | `1` | `0x20` |
| `GL_ARB_texture_compression` | `0x200a6270` | `1` | `0x20` |
| `gl_BumpMode` | `0x200a61d0` | `1` | `0x0` |
| `gl_BumpShadowing` | `0x200a61f8` | `0` | `0x0` |
| `gl_Clear` | `0x200a5f28` | `0` | `0x0` |
| `gl_DrawBuffer` | `0x200a5fc8` | `GL_BACK` | `0x0` |
| `gl_Driver` | `0x200a5fa0` | `opengl32` | `0x20` |
| `GL_EXT_bgra` | `0x200a6338` | `1` | `0x20` |
| `GL_EXT_Compiled_Vertex_Array` | `0x200a6360` | `1` | `0x20` |
| `GL_EXT_paletted_texture` | `0x200a6400` | `1` | `0x20` |
| `GL_EXT_secondary_color` | `0x200a63d8` | `1` | `0x20` |
| `GL_EXT_separate_specular_color` | `0x200a63b0` | `1` | `0x20` |
| `GL_EXT_swapcontrol` | `0x200a6310` | `1` | `0x20` |
| `GL_EXT_texture_cube_map` | `0x200a6388` | `1` | `0x20` |
| `GL_EXT_texture_env_add` | `0x200a6450` | `1` | `0x20` |
| `GL_EXT_texture_filter_anisotropic` | `0x200a6428` | `0` | `0x20` |
| `gl_Finish` | `0x200a5f00` | `1` | `0x0` |
| `gl_Ignore_Errors` | `0x200a6040` | `0` | `0x0` |
| `gl_Log` | `0x200a5f50` | `0` | `0x0` |
| `gl_MaxTextureSize` | `0x200a6018` | `0` | `0x20` |
| `gl_MipProcedures` | `0x200a5ff0` | `0` | `0x0` |
| `gl_NoHWfog` | `0x200a6108` | `0` | `0x0` |
| `GL_NV_fence` | `0x200a64c8` | `0` | `0x20` |
| `GL_NV_register_combiners` | `0x200a64f0` | `1` | `0x20` |
| `GL_NV_texgen_emboss` | `0x200a6540` | `0` | `0x20` |
| `GL_NV_texgen_reflection` | `0x200a6518` | `1` | `0x20` |
| `GL_NV_texture_env_combine4` | `0x200a6478` | `1` | `0x20` |
| `GL_NV_texture_rectangle` | `0x200a6590` | `0` | `0x20` |
| `GL_NV_texture_shader` | `0x200a65b8` | `0` | `0x20` |
| `GL_NV_vertex_array_range` | `0x200a64a0` | `1` | `0x20` |
| `GL_NV_vertex_program` | `0x200a6568` | `1` | `0x20` |
| `gl_OffsetFactor` | `0x200a6130` | `-1` | `0x0` |
| `gl_OffsetUnits` | `0x200a6158` | `-2` | `0x0` |
| `gl_PreBuildGeometry` | `0x200a6180` | `1` | `0x0` |
| `gl_Primitives` | `0x200a60b8` | `0` | `0x0` |
| `gl_RB_Tris` | `0x200a6090` | `2048` | `0x20` |
| `gl_RB_Verts` | `0x200a6068` | `1024` | `0x20` |
| `gl_Round_Down` | `0x200a5f78` | `0` | `0x10` |
| `GL_SGIX_depth_texture` | `0x200a65e0` | `1` | `0x20` |
| `GL_SGIX_shadow` | `0x200a6608` | `1` | `0x20` |
| `gl_SquareTextures` | `0x200a5ed8` | `1` | `0x10` |
| `gl_Stereo` | `0x200a60e0` | `0` | `0x20` |
| `gl_SwapInterval` | `0x200a61a8` | `0` | `0x0` |
| `gl_TextureFilter` | `0x200a5eb0` | `GL_LINEAR_MIPMAP_NEAREST` | `0x0` |
| `gl_UseExtensions` | `0x200a6220` | `1` | `0x20` |

---

## Original Direct3D 8 CVars (`RendD3D8.dll` — 27 CVars)

Decoded from `RegisterD3D8Cvars` (`0x200673d0`, descriptor range `0x20098260..0x20098670`) in `NMG/HTT/Bin/RendD3D8.dll` (SHA-256 `61ea2d2a7003d635a9269e87a6833f8ca8d45c088b793e6d203ce17950f90d06`) and verified live under Wine. All 27 entries are typed as `ShineConsoleVariable` and named `g_cvar_<name>` in Ghidra. `ConsoleVariableRegister` (`0x10125bb0` in `ShineEng.dll`) maps the `d3d8_` prefix to `[Direct3D8]` in `Shine.ini` (while legacy Direct3D 7 `RendD3D.dll` maps `d3d_` to `[Direct3D]`).

| Name | Address | Default | Flags |
| --- | --- | --- | --- |
| `d3d8_3DFXAllowWindow` | `0x20098468` | `1` | `0x0` |
| `d3d8_AllowSoftware` | `0x20098260` | `0` | `0x20` |
| `d3d8_BumpMode` | `0x200983f0` | `2` | `0x0` |
| `d3d8_BumpType` | `0x20098418` | `0` | `0x20` |
| `d3d8_Certified` | `0x20098490` | `1` | `0x0` |
| `d3d8_Clear` | `0x200982b0` | `0` | `0x0` |
| `d3d8_DecalOffset` | `0x20098670` | `15` | `0x0` |
| `d3d8_DeviceIID` | `0x200983c8` | `HAL` | `0x20` |
| `d3d8_ForceSoftwareVP` | `0x200985a8` | `0` | `0x0` |
| `d3d8_LightmapOnly` | `0x20098300` | `0` | `0x0` |
| `d3d8_Log` | `0x200982d8` | `0` | `0x0` |
| `d3d8_LowDetailSkins` | `0x200984e0` | `0` | `0x0` |
| `d3d8_LowDetailWorld` | `0x200984b8` | `0` | `0x0` |
| `d3d8_MaxTextureSize` | `0x200983a0` | `0` | `0x20` |
| `d3d8_MipBump` | `0x20098378` | `0` | `0x0` |
| `d3d8_MipProcedures` | `0x20098350` | `0` | `0x0` |
| `d3d8_NoDeviceID` | `0x20098558` | `0` | `0x0` |
| `d3d8_NoHWfog` | `0x20098620` | `0` | `0x0` |
| `d3d8_PrebuildGeometry` | `0x20098648` | `1` | `0x0` |
| `d3d8_RB_Tris` | `0x200985f8` | `2048` | `0x20` |
| `d3d8_RB_Verts` | `0x200985d0` | `1024` | `0x20` |
| `d3d8_Round_Down` | `0x20098328` | `0` | `0x10` |
| `d3d8_SquareTextures` | `0x20098288` | `1` | `0x10` |
| `d3d8_UseMipmapping` | `0x20098580` | `1` | `0x0` |
| `d3d8_UseTrilinear` | `0x20098530` | `0` | `0x0` |
| `d3d8_UseTriplebuffering` | `0x20098508` | `0` | `0x0` |
| `d3d8_UseVSync` | `0x20098440` | `0` | `0x0` |
