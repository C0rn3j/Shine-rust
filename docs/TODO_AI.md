# TODO_AI: Native Engine & Renderer Parity Checklist

Checklist of what is needed for `ShineNative` (64-bit Linux) and `ShineNative.exe` (64-bit Windows) to reach full feature parity with the original C++ `Shine.exe` + `ShineEng.dll` + `RendOGL.dll` + `Bass.dll` implementation.

---

## Current Baseline (Already Implemented)

- [x] Startup & initialization: command-line parsing (`startup.rs`), `Profiles.ini` / `Shine.ini` / `Strings.ini` loading, command & cvar registration (`runtime.rs`).
- [x] Windowing & GL context: SDL3 + OpenGL window creation, fullscreen/windowed resolution from `Shine.ini`, event loop & input translation (`sdl3_window.rs`).
- [x] Intro movies: RIFF/AVI Cinepak (`cvid`) + PCM decoder (`avi.rs`), SDL3 audio + OpenGL playback, `ESC` skip, `[Player] Intro_played` update.
- [x] Menus (partial): `Interface.ini` `[MainWnd]` layout, animated sky/clouds + fog background, rotating 3D `DeskLogo.smd` with fire effector, bitmap fonts (`.fnt`) with single-byte codepage preservation (CP1250/CP1251/CP1252), `[SGWnd]` Single Player mission browser (`SingleRules.scr`), console overlay toggle.
- [x] World & audio (partial): OGG Vorbis menu/map music playback via `Data/Music/` + SDL3 audio stream (`music.rs`, `sdl3_window.rs`), `.slv` map loading + two-pass lightmapped OpenGL world view + BSP collision walk/jump + basic HUD (`map_view.rs`).
- [x] Asset parsers (offline/library): `.slv` geometry/collision/runtime/lightmaps, `.smd`, `.sma`, `.sms`, `.eff` effectors, `.fnt` fonts, `.zip` resource archives, OGG music reader (`music.rs`), UDP/packet codec primitives (`network.rs`).

---

## 1. Engine Core, Console & Configuration

- [ ] **Command execution loop**: dispatch queued commands in `engine_state.command_buffer` (`map <name>`, `connect <addr>`, `disconnect`, `quit`, `exec <cfg>`, `record`, `playdemo`, `say`, `bind`, cvar gets/sets).
- [ ] **Console parity**: command history (Up/Down), tab completion, scrollable output buffer, cvar/command listing (`cmdlist`, `cvarlist`), live toggling & key binding from console.
- [ ] **Config persistence**: write modified settings, player profile changes, key bindings, and video/audio options back to the active profile INI (`Shine.ini`) and `Profiles.ini`.
- [ ] **Localization & codepage**: use `Strings.ini` consistently for all UI/HUD/error strings instead of hardcoded English fallbacks; keep all game/UI text as raw single-byte codepage bytes (CP1250/CP1251/CP1252) when rendering with `.fnt` bitmap fonts.
- [ ] **Dedicated server mode (`-dedicated`)**: headless main loop without SDL3/OpenGL window, stdin/stdout console commands, server tick loop.

---

## 2. Frontend Menus (`Interface.ini`) & HUD

- [ ] **Single Player (`[SGWnd]`)**: wire `Start` to actually load the selected `.slv` map with selected bot skill and `SingleRules.scr` bot list/rules; handle campaign progression/unlocks if applicable.
- [ ] **Multiplayer (`[MGWnd]`)**:
  - [ ] Host Server sub-panel (map, game mode DM/TDM/CTF, frag/time/capture limits, max players, port, dedicated/listen).
  - [ ] Server browser (LAN UDP broadcast + Master Server query, ping, player count, map/mode columns, `Join` / `Connect`).
- [ ] **Settings (`[SetWnd]`)**:
  - [ ] Video tab: native Display provides session-only fullscreen and a fixed windowed resolution cycle, plus saved VSync (when supported), map-owned texture filtering, static lightmaps, vertical FOV and approximate scene brightness. Resolution/FOV/brightness use the left and right halves of their rows. Brightness is an overlay, not gamma; texture quality, enumerated display modes, fullscreen/resolution persistence and original UI parity remain unimplemented; filtering does not cover every model texture.
  - [ ] Audio tab: native Sound provides saved music and effects volume and mute, including active SDL streams; left/right halves adjust volume. Music disabled by startup switches remains disabled. Device selection, original UI parity, and a complete sound engine remain unimplemented.
  - [ ] Controls tab: native Controls saves mouse sensitivity, invert Y, captured/drag-to-look mode and movement/jump/fly-down bindings. Bindings accept A-Z or Space and swap conflicts; other actions, mouse buttons, raw-input selection and original UI parity remain unimplemented.
  - [ ] Player / Profile tab (player name, model/skin preview, team/color, create/switch/delete profile).
- [ ] **Demo (`[DMWnd]`) & About (`[AboutWnd]`)**:
  - [ ] Launch `.dem` playback from Demo list (`Data/Demos/`).
  - [ ] Render original credits/about text in `[AboutWnd]`.
- [ ] **In-game HUD**:
  - [ ] Health, armor, ammo/clip, weapon icons & selection bar.
  - [ ] Crosshair, damage indicators, hit/kill feed, pickup notifications.
  - [ ] Scoreboard (`Tab`: frags, deaths, ping, team scores, CTF flag status). Native preview shows sorted hold-Tab frag standings and a top-right target / red / blue / personal HUD. CTF displays preview capture totals and flag states. Team, Deathmatch and CTF matches end at the target; wins record the next mission under the user's ShineNative data directory while all missions remain selectable for testing. Kill attribution and suicide penalties are approximations, and player team 1 is assumed. Overflow is counted but not scrollable; ping, original scoring rules and full UI parity remain unimplemented.
  - [ ] In-game chat input (`say` / `say_team`) and pause/escape menu.

---

## 3. 3D World, Models & Effector Rendering (`RendOGL` Parity)

- [ ] **World (`.slv`) rendering**:
  - [x] Render static level faces from `slv_geometry.rs` with world textures + lightmap multitexturing (`lightmap.rs`) (two-pass lightmapping in `map_view.rs`).
  - [ ] Rotating brush preview positions and rotates `func_rotating` models, including both Enter rotators. Point collision and conservative box collision follow the pose. Player entry into directly linked `trigger_multiple` volumes toggles rotators; approximate tangential pushing and rate-limited blocked damage apply to the player. Trigger timing and other trigger types, bots, full swept pushing/crushing, mirror reflections, and original timing remain unsupported or unverified.
  - [ ] Portal / visibility / frustum culling (`slv_runtime.rs`) so large maps run at full speed.
  - [ ] Animated/flickering lightmap styles and dynamic point lights (muzzle flashes, explosions, rockets, CTF flags).
  - [ ] Skybox / scrolling sky & cloud layers, water/alpha/additive transparent world surfaces, fog distance/color.
- [ ] **Models & animation (`.smd`, `.sma`, `.sms`, `skeleton.rs`)**:
  - [ ] Render third-person player models with skeletal/keyframe blending (`sms_animation.rs` / `sma.rs`), team/skin textures, and attached weapons. Native bots sample shipped SMA actions or descriptor-selected SMS fallback (including Fatman), idle/walk/run leg actions, pistol upper-body and firing layers, and an approximate death action held until respawn. A pistol attachment follows the animated `Weapon` bone alias where supported; flash, other bot weapons, original transitions, materials and placement remain incomplete or approximate, and visual behavior is unverified.
  - [ ] Render first-person weapon viewmodels (idle, fire, reload, switch animations + muzzle flash). Native draws dedicated weapon and arm meshes with per-bone base textures and an approximate chrome pass, and samples shipped skeletal actions at standing and fire descriptor frames. Action clocks, transitions and weapon-specific loops are approximate; lighting, other material effects, muzzle flash, reload, switch, placement and visual parity remain incomplete or unverified.
  - [ ] Render world pickups (weapons, ammo, health, armor, powerups, CTF flags) with rotation/bobbing.
- [ ] **Effectors & particles (`.eff` / `effector.rs`)**:
  - [ ] Full runtime evaluator for `.eff` scripts (additive/alpha blending, UV scroll/anim, sprites, trails, beams, fire, smoke, sparks, blood/impact decals). Native direct hits on bots use brief deterministic red particle previews; no blood decals, original effects, splash-hit blood, or visual parity are implemented.
- [ ] **Screenshots & gamma**: `screenshot` command saving TGA/PNG and hardware/shader gamma ramp support.

---

## 4. Gameplay Simulation, Physics & Bot AI

- [ ] **Player physics & collision**:
  - [ ] Quake/HTT-style movement (walk, run, jump, crouch, air control, stairs, slopes, water/triggers) colliding against `.slv` BSP/planes (`slv.rs`).
  - [ ] Doors, elevators, jump pads, teleporters, damage zones, and scripted map triggers.
- [ ] **Weapons & combat**:
  - [ ] All weapons (rate of fire, reload, spread/recoil, hitscan vs projectile, splash damage, knockback, ammo consumption).
  - [ ] Damage, armor absorption, death/ragdoll or death animation, respawn timers, gibs/effects.
- [ ] **Game rules & modes**:
  - [ ] Deathmatch, Team Deathmatch, Capture The Flag. Native CTF has approximate proximity pickup, drop on death, teammate return, a 30-second automatic return, capture scoring and basic bot objective movement; original rules, timing, flag models, full bot navigation and gameplay parity remain unverified.
  - [ ] Single Player mission rules from `SingleRules.scr` (target frag/score limits, scripted messages/instructor triggers, win/loss flow).
- [ ] **Bot AI**:
  - [x] Parse entity records in `Scripts/*.map` and single-player roster arguments. Native single-player loads models and supplies basic approximate pursuit, hitscan combat, and respawning.
  - [x] Decode the original instruction object's bounded event type/subtype subscription slots and provide a standalone exact-pair router. Gameplay does not yet feed it events or execute instruction callbacks; native delivery order and lifecycle remain unresolved.
    - Static ShineEng `S_Respawn` callback at `0x100c45b0` conditionally deletes AI objects, resets internal queues via `0x100cd6b0`, and sets bit `0x1000` at AI-world offset `0x13f4`. `0x100f7860` turns that bit into a button state and `0x100f7d50` emits user-command button bit 0; `ServerProcessClientMoveCommand` accepts that bit after the death deadline. The death path at `0x10116dc1` sets the deadline to time + 2.0 seconds. Native bots model the attack-button state and deadline but assume the request is held while dead rather than executing the AI event and callback; timing and spawn placement remain runtime-unverified.
  - [ ] Interpret the bot logic records, improve animation and implement accurate combat. Patrol uses shipped BotMaps reference-point links as an approximation; bots use the native player's approximate teleport, jump-pad and hazard rules, but special navigation semantics are not implemented. Approximate team targeting currently assumes the player is team 1. Static ShineEng evidence shows Impossible uses the Hard roster and a 1.5 bot damage factor; gameplay parity is unverified.
  - [ ] Navigation/waypoint/item-seeking, obstacle avoidance, target acquisition, strafing/dodging, CTF flag offense/defense.
    - [ ] Match the three deviation callbacks. Static comparison against `Bin/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`); see Ghidra bookmarks `Deviation audit`. No paired runtime trace yet.
      - **GL `100a8380`** walks `C_GrenadeState`, collects nearby waypoint references (`100a8160`, time slot 5), evaluates distances with and without gravity (`100a7500`, `100a6cc0`) and scores candidate directions (`100a7d70`).
      - **RL `100ab380`** uses `C_RocketState`, its own collector (`100ab160`, time slot 3), gravity and ordinary distance routines (`100aa230`, `100a9590`) and direction scorer (`100aad70`).
      - Both collectors check distance ≤512 and time remaining <3 s, with a 32-entry limit. These are collection filters. The shared danger score (`100a6bf0`) adds squared penalties for predicted path distance <100, an extra penalty below 48, and explosion distance <200. Both callbacks consult jump speed and maintain a counter in slot 0.
      - `src/frontend/map_view/sim_bots.rs::step_bots_with_rules_and_projectiles` instead stops at the first qualifying projectile, even when both sides are blocked. It skips self shots, checks current distance (GL <200, others <320), speed >10, approach cosine >0.5 and perpendicular distance <128, then tries two lateral directions. A stationary grenade cannot trigger this check. There is no predicted blast score.
      - **OTHER `100ac8a0`** uses nearest-enemy state, AI digit 2, `rand` gates, a cumulative weighted draw from `g_aFastRandTable256`, and stored choice/timing. `100ac560` evaluates gravity-adjusted box traces and nearby navigation hazards including `trigger_hurt`. Native `src/engine/bot_logic.rs` reads `OB_OTHER_Deviation` weights, but the combat loop uses them for retreat bias and a periodic side switch with `bot_strafe_clear`. `FightingEvas` (`100bcc60`) is a separate callback.

---

## 5. Networking & Multiplayer

- [ ] **UDP transport (`network.rs`)**: non-blocking client/server socket loop on configured port (default `27960`).
- [ ] **Protocol parity**: handshake/challenge, reliable command channel + unreliable snapshot channel, client input packets, server entity state replication, delta compression.
- [ ] **Prediction & interpolation**: client-side movement prediction + reconciliation, entity snapshot interpolation, lag compensation/ping display.
- [ ] **Master server & LAN**: LAN broadcast discovery, master server heartbeat & server browser query.

---

## 6. Audio & Music (`Bass.dll` Parity)

- [x] **Music playback (`music.rs`)**: wire `rodio` / SDL3 audio stream to play OGG menu & map music tracks with looping, track switching, and `Shine.ini` volume control.
- [ ] **3D / 2D SFX engine**: load `.wav` sound effects from `Data/Sounds/`, mix multiple concurrent channels via SDL3 audio with 3D distance attenuation and stereo panning. Native bot pistol shots and pain/death voices use approximate distance attenuation. Voice directories follow the selected engine's model mapping; pain thresholds use remaining health as an approximation. Sound selection, attenuation and playback remain unverified in-game; stereo panning is unimplemented.
- [ ] **Menu & UI sounds**: button hover/click, console open/close, chat beep.

---

## 7. Demos, Video & Packaging

- [ ] **Demo recording & playback (`.dem`)**: record server/client snapshots to `Data/Demos/*.dem` and play back with pause/seek/speed controls.
- [ ] **Windows `ShineNative.exe` polish**:
  - [ ] Attach app icon (`icon.rc`) and optional `-mwindows` subsystem once console diagnostics are no longer required for debugging.
  - [ ] Bundle/document 64-bit `SDL3.dll` alongside `ShineNative.exe` (and `libSDL3.so` expectation on Linux).
