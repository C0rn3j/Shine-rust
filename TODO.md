# TODO

# General
- [ ] Things in [TODO_AI.md](TODO_AI.md)
- [ ] Restructure/cleanup the codebase when things are relatively done to not have single-file behemots spanning XXk lines
- [ ] Note down all the game releases and get ALL of them as properly dumped as possible (.BIN +.CUE dump since it's a DATA+AUDIO game disc)
- [ ] An unresearched curiosity is that this 2001 engine and game had VR support via its `interrack.dll` which implements an InterTrax tracker.

# ShineNative
## Bugs/Implementation
- [ ] git filter out the mess out of the history when the project stabilizes
- [x] Landing a jump bugs out the weapon animation for a frame or so (Matched OG `ClientBuildCameraView` / `ClientCalculateViewWeaponTransform` / `StepDampedSpringVector3`: stopped zeroing `signed_stride` while airborne in `render.rs`, unified live viewmodel `view_basis` across `eff_roll_deg == 0.0` in `viewmodel.rs`, and replaced the ad-hoc `ViewWeaponSpring` with the exact vertical landing spring in `springs.rs`.)
- [ ] SnowNO1/2 have a box around them and it seems that's an OG bug
- [ ] arm64 builds for Windows & Linux for everything
- [ ] Fix OG bug swith mirrors darkening - we didn't have this one but more correct rendering parity introduced it - hide it behind a legacy flag
- [ ] Test the easter egg mode implementation in shinenative
- [ ] Investigate and implement `savegame` / `loadgame` in ShineNative. The original `save` / `load` commands are no-ops.
  - [ ] Test a save/load round trip in a staged copy of the original game. Verify which modes support it, what state survives and whether the menus expose it.
  - [x] Document the slot format and version checks in [SAVEGAME-RE.md](docs/SAVEGAME-RE.md). Static leads in `ShineEng.dll`: `ServerWriteSaveGameFiles` (`0x10058410`), `ServerLoadSaveGameFiles` (`0x10058730`), `slot%i`, `CServer.sve`, `EventHeap.sve`, and `CSObjects.map`.
  - [x] Complete `CSObjects.map` entity state and `EventHeap.sve` / `Events.map` serialization (`src/engine/savegame.rs` + `savegame`/`loadgame` player state round-tripping). Non-player world entities/movers/events remain future work.
- [ ] Multiplayer
  - [ ] Dedicated headless server mode
- [ ] Not all cvars are implemented, see [CONSOLE-COMMANDS.md](docs/CONSOLE-COMMANDS.md)
- [ ] ShineMap is the map compiler - Rust port has near-parity and already usable
- [ ] TrenchBroom is a FOSS map editor - we should ship a config for HT:TG in it - opened over at https://github.com/TrenchBroom/TrenchBroom/pull/5679 - it also only supports .zip textures from the more normal formats and seemingly in a different folder structure than just a flat one
  - [ ] Port de_dust2 for fun
- [x] The view camera in first person is slightly off compared to OG by some degrees/positioning - maybe fixed
- [x] Language selection (Game Options language selector, `Strings.ini`/`Interface.ini`/`credits.ini`/`Scripts` localization, and `Data/Localization/<Language>/` pack overrides)
- [x] Player shadows render mildly weirdly perhaps - maybe fixed
- [x] Test Ultra setting with better graphics - add a new ultra setting or something, denoting it's higher than original (Added `Ultra` World Detail preset `world_detail = 3` / `CurveSubdivisions = 1.0` + `lod_bias = 100.0` in `slv_geometry.rs`, `settings.rs`, `render.rs`, and `input.rs`.)
- [ ] A lot of ambient sounds are likely missing
- [ ] AI shooting shotgun does not play reload sounds - they don't need to reload it in the first place they spam it faster than player can
- [ ] Bump mapping renders like garbage and I cannot get it working in OG game to compare if it's supposed to look so dark - DOT3 is "directional normal mapping" and EMBM is environment-mapped bump mapping - OGP only supports DOT3 and DX8 supports both (sigh)
- [ ] Touch controls - without it the web version is sucky on mobile
- [ ] AI behavior isn't perfect - should be raather close though
- [ ] Verify if the Djikstra pathing makes more sense after OG AI behavior is fully&correctly implemented
- [x] Fully working demo playback - very likely completely done
- [ ] Fully working demo recording
- [ ] Pistol casing smoke should be way more subtle, same as OG version
- [ ] Grenade launcher projectile should generate smoke better
- [ ] Grenade launcher explosion is missing the explosion portion (sparks are supposed to be there but aren't all of it)
- [x] Match grenade free flight, static bounces, settling and fuse timing in the [projectile comparison suite](docs/PROJECTILE-TESTING.md).
- [ ] Extend projectile comparisons to firing offsets, moving platforms, actor hits, damage and knockback.
- [ ] Elektra beam seems mildly off and does not render beam from enemy players - OG game has it weirdly off in a different way too - add player tests
- [x] Elektra beam rendering is somewhat different from OG - maybe fixed
- [x] Swimming in The Metal Guards toxic watter is nonexistent it's treated as normal movement more or less - maybe implemented
- [ ] On that 3th map the pool water level meeting the air seems to have acouple brown pixels that shouldn't be there
- [x] On that 3th map the water animation is a bit off - maybe fixed
- [ ] 4th map (Archaic Future) has acid rendering in mildly different color from OG and the liquid ripples are probably stronger than original?
- [ ] Re-encode the OST tracks from the original CD Audio to opus, should save a bunch of space, put a script in /scripts for it
- [ ] Convert .wav to .flac losslessly, saves 7MiB
- [ ] Swap Rust dep to `hasenbanck/sevenz-rust2` after a tag past v0.30.0 exists https://github.com/hasenbanck/sevenz-rust2/tags
- [x] Bots instasnap arms up when firing instead of aiming weapon all the time, their weapon is lowered always unless they're shooting at the literal moment (Matched `PlayPlayerStandingWeaponAnim` `0x10115c00` and `PlayPlayerRunningWeaponAnim` `0x10115d40` in `bot_animation_slots` in `types.rs`.)
- [x] Weapon pickup does instant switch and is usable immediately I think it shows up slowly in the original as with a normal weapon switch (Matched `PickupWeaponItem` `0x1011a910` -> `SelectEntityNextWeapon` `0x1011ab90`: triggers `WeaponSwitchState::Holster` animation.)

## Notes
- [ ] Shooting out screens does audio which the OG game does not do, but it sounds good, decide whether to keep it, if so, note it in Liberties Taken section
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
