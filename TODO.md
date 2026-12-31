# TODO

# General
- [ ] Things in [TODO_AI.md](TODO_AI.md)
- [ ] Restructure/cleanup the codebase when things are relatively done to not have single-file behemots spanning XXk lines
- [ ] Note down all the game releases and get ALL of them as properly dumped as possible (.BIN +.CUE dump since it's a DATA+AUDIO game disc)
- [ ] An unresearched curiosity is that this 2001 engine and game had VR support via its `interrack.dll` which implements an InterTrax tracker.

# ShineNative
## Bugs/Implementation
- [ ] Note down bugs in quake 2 and stolen code from quake 2 in readme - In quake-2/game/g_phys.c:517, there's this comment:
  // FIXME: this doesn't acount for rotation
  ShineEng's corresponding function at 0x1004aec0 preserves precisely that behavior: when attempting to restore a pushed entity's position, it reverses translation while leaving the rotational displacement intact.

- [ ] Icon missing on Plasma
- [ ] EffectLab possibly has animations spawning in the wrong bays after things were moved around
- [ ] 100% 1:1 decomp of ShineEng, RendOGL, RendD3D8, ShineMap v50, v51
- [ ] UI player controls are not fully implemented
- [ ] Optimize rendering and measure max FPS on various maps/positions? Probably wait until we decomp rendogl proper and have full demo playback parity
- [ ] ShineEd.exe - SMD/model animation editor
- [ ] git filter out the mess out of the history when the project stabilizes
- [x] arm64 builds for Windows & Linux for everything - should be done
- [ ] Test the easter egg mode implementation in shinenative - animations & (possibly)sounds are slightly off
- [ ] Investigate and implement `savegame` / `loadgame` in ShineNative. The original `save` / `load` commands are no-ops.
  - [ ] Test a save/load round trip in a staged copy of the original game. Verify which modes support it, what state survives and whether the menus expose it.
  - [x] Document the slot format and version checks in [SAVEGAME-RE.md](docs/SAVEGAME-RE.md). Static leads in `ShineEng.dll`: `ServerWriteSaveGameFiles` (`0x10058410`), `ServerLoadSaveGameFiles` (`0x10058730`), `slot%i`, `CServer.sve`, `EventHeap.sve`, and `CSObjects.map`.
  - [x] Complete `CSObjects.map` entity state and `EventHeap.sve` / `Events.map` serialization (`src/engine/savegame.rs` + `savegame`/`loadgame` player state round-tripping). Non-player world entities/movers/events remain future work.
- [ ] Multiplayer
  - [ ] Dedicated headless server mode
- [ ] Some cvars are not implemented, see [CONSOLE-COMMANDS.md](docs/CONSOLE-COMMANDS.md)
- [ ] ShineMap is the map compiler - Rust port has near-parity and already usable
- [ ] TrenchBroom is a FOSS map editor - we should ship a config for HT:TG in it - opened over at https://github.com/TrenchBroom/TrenchBroom/pull/5679 - it also only supports .zip textures from the more normal formats and seemingly in a different folder structure than just a flat one
  - [ ] Port de_dust2 for fun
- [x] Language selection (Game Options language selector, `Strings.ini`/`Interface.ini`/`credits.ini`/`Scripts` localization, and `Data/Localization/<Language>/` pack overrides)
- [x] Test Ultra setting with better graphics - add a new ultra setting or something, denoting it's higher than original (Added `Ultra` World Detail preset `world_detail = 3` / `CurveSubdivisions = 1.0` + `lod_bias = 100.0` in `slv_geometry.rs`, `settings.rs`, `render.rs`, and `input.rs`.)
- [ ] A lot of ambient sounds are likely missing
- [ ] AI shooting shotgun does not play reload sounds - they don't need to reload it in the first place they spam it faster than player can
- [ ] Bump mapping renders like garbage and I cannot get it working in OG game to compare if it's supposed to look so dark - DOT3 is "directional normal mapping" and EMBM is environment-mapped bump mapping - OGP only supports DOT3 and DX8 supports both (sigh)
- [ ] Touch controls - without it the web version is sucky on mobile
- [ ] AI behavior isn't perfect - should be raather close though
- [ ] Verify if the Djikstra pathing makes more sense after OG AI behavior is fully&correctly implemented
- [ ] Pixel perfect demo render playback
- [ ] Fully working demo recording
- [ ] Extend projectile comparisons to firing offsets, moving platforms, actor hits, damage and knockback.
- [ ] Elektra beam seems mildly off and does not render beam from enemy players - OG game has it weirdly off in a different way too - add player tests
- [x] Elektra beam rendering is somewhat different from OG - maybe fixed
- [x] Swimming in The Metal Guards toxic watter is nonexistent it's treated as normal movement more or less - maybe implemented
- [ ] On that 3th map the pool water is brighter/darker than it should be and the middle of the underbridge is not rendering, seems to be some inverted render rule since it renders from within a wall
- [ ] 4th map (Archaic Future) has acid rendering in mildly different color from OG
- [ ] Re-encode the OST tracks from the original CD Audio to opus, should save a bunch of space, put a script in /scripts for it
- [ ] Convert .wav to .flac losslessly, saves 7MiB
- [ ] Swap Rust dep to `hasenbanck/sevenz-rust2` after a tag past v0.30.0 exists https://github.com/hasenbanck/sevenz-rust2/tags

## Notes
- [ ] Savegame/Loadgame is completely bust on Shine.exe - we're hooking it to the point where it loads without 10 different crashes, but it's still unplayable
- [ ] Fix OG bug swith mirrors darkening - we didn't have this one but more correct rendering parity introduced it - hide it behind a legacy flag
- [ ] Being on the semi-secret ceiling railing on Enter and shooting at the rotating smg pickup deletes shadows for a couple seconds, this is an OG bug
- [ ] Shooting out screens does audio which the OG game does not do, but it sounds good, decide whether to keep it, if so, note it in Liberties Taken section and make sure all displays have the sound
- [x] Player shadows render mildly weirdly perhaps - maybe fixed and shadows are rather broken on OG
- [x] SnowNO1/2 have a square box of light around them - an OG bug
- [x] Ladder in The Metal Guards water closer to spawn is invisible from one side - this bug is present in the OG version too, probably a mapping mistake
- [x] Chamber of Black Cross room with +100hp medkit can close the door behind player staying in for too long, locking them there, it won't open again - bug present in OG too
- [x] Some maps are poorly made, like Deus Ex Machina top(far up) left wall in the big room, and have overlapping textures causing them to mildly flicker
- [x] Jumping and moving a tiny bit right before landing makes character "run" to the side for a small bit sometimes - This is OG behavior

# Shine.exe
- [ ] Fix missing [Input] crash - DMP is there
- [ ] Add normal OS-detected resolution modes, og game maxes out at 1600x1200 - maybe don't show 16-bit colors modes either :D
- [ ] Log everything to `Shine.log` currently networking logs are only in GUI console but not the actual log file... and some things possibly only in the ingame console???
- [ ] Looks like 3dfxogl.dll might be needed too and comes wrongly capitalized in the source files, should be 3dfxOGL.dll
- [ ] (maybe) Rework the netcode - currently it's very prone to being axed by NAT/firewall due to the stupid way ports get assigned
- [ ] (maybe) Fully reimplement ShineEng.dll in Rust
- [ ] (maybe) Fully reimplement RendOGL.dll in Rust
