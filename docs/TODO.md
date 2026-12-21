# TODO

# General
- [ ] Things in [TODO_AI.md](./TODO_AI.md)
- [ ] Restructure/cleanup the codebase when things are relatively done to not have single-file behemots spanning XXk lines
- [ ] Port the game to run in a browser without massive artifacting (i.e. newer OpenGL or send a PR to implement misisng/broken features)
- [ ] Note down all the game releases and get ALL of them as properly dumped as possible (.BIN +.CUE dump since it's a DATA+AUDIO game disc)
- [ ] An unresearched curiosity is that this 2001 engine and game had VR support via its `interrack.dll` which implements an InterTrax tracker.

# ShineNative
## Bugs/Implementation
- [ ] Multiplayer
- [ ] Dedicated headless server mode
- [ ] When having a solidly finished implementation, start ignoring `.ini` files and just use a singular `.toml` file for config
- [x] Language selection (Game Options language selector, `Strings.ini`/`Interface.ini`/`credits.ini`/`Scripts` localization, and `Data/Localization/<Language>/` pack overrides)
- [ ] Shadows - they're hella fucky even on the OG version though
- [ ] Jumping and moving a tiny bit before landing and letting go of WSAD makes character "run" to the side for a small bit sometimes
- [x] Graphics a bunch of commits before a21a98e5d345057a5021015cbfb0670a31548263 got severely reduced, probably by removing the good renderer it guessed and using accurate textures - add a new ultra setting or something, denoting it's higher than original (Added `Ultra` World Detail preset `world_detail = 3` / `CurveSubdivisions = 1.0` + `lod_bias = 100.0` in `slv_geometry.rs`, `settings.rs`, `render.rs`, and `input.rs`.)
- [ ] Shooting out screens is one bullet only again instead of correct damage calc
- [x] Getting stuck in the wall on metal refinery is still a thing (Added bounded `box_solid` seam-unstuck nudge in `step_player_with_actors` in `sim.rs`.)
- [x] AI does not give a shit about weapon cooldowns - they can fire shotguns really fast for example - maybe done?
- [ ] AI behavior isn't perfect - they get stuck
- [ ] Corpses get stuck mid air where they died
- [ ] Scoreboard HUD on top right displays wrong - 4 elements instead of 3 on CTF etc
- [ ] Fully working demo playback
- [ ] Fully working demo recording
- [ ] Der Z Generator - jumping on elevator railing gets you stuck mid jump for a bit
- [ ] Cooldown on death
- [ ] Start matches in spectator mode
- [ ] Jumping on elevators moving up is bad
- [ ] Gib blood spray does not seem to render all components, esp. the "fog" of blood
- [ ] Pistol casing smoke should be way more subtle, same as OG version
- [ ] Grenade launcher projectile should generate smoke better, and also generate debris
- [ ] Grenade launcher explosion is missing the explosion portion (sparks are supposed to be there but aren't all of it)
- [ ] Grenade launcher projectile physics are wrong
- [ ] Rocket launcher projectile does not generate debris on hit
- [ ] Sonic does not render the expanding explosion on impact properly
- [ ] Swimming in The Metal Guards toxic watter is nonexistent it's treated as normal movement more or less
- [ ] On that 3th map the pool water level meeting the air seems to have acouple brown pixels that shouldn't be there
- [ ] On that 3th map the water animation is a bit off
- [ ] Jumping out of water shouldn't be possible
- [ ] 4th map (Archaic Future) has acid rendering in mildly different color from OG and the liquid ripples are probably stronger than original?
- [x] Bots instasnap arms up when firing instead of aiming weapon all the time, their weapon is lowered always unless they're shooting at the literal moment (Matched `PlayPlayerStandingWeaponAnim` `0x10115c00` and `PlayPlayerRunningWeaponAnim` `0x10115d40` in `bot_animation_slots` in `types.rs`.)
- [x] Weapon pickup does instant switch and is usable immediately I think it shows up slowly in the original as with a normal weapon switch (Matched `PickupWeaponItem` `0x1011a910` -> `SelectEntityNextWeapon` `0x1011ab90`: triggers `WeaponSwitchState::Holster` animation.)

## Notes
- [ ] Shooting out screens does audio which the OG game does not do, but it sounds good, decide whether to keep it, if so, note it in Liberties Taken section
- [x] Ladder in The Metal Guards water closer to spawn is invisible from one side - this bug is present in the OG version too, probably a mapping mistake

# Shine.exe
- [ ] Fix missing [Input] crash - DMP is there
- [ ] Fix crash on loading up Requiem in MP - reimplemented RendOGL.dll should do it without explicitly fixing it in the og renderer
- [ ] Add normal OS-detected resolution modes, og game maxes out at 1600x1200 - maybe don't show 16-bit colors modes either :D
- [ ] Log everything to `Shine.log` currently networking logs are only in GUI console but not the actual log file... and some things possibly only in the ingame console???
- [ ] Looks like 3dfxogl.dll might be needed too and comes wrongly capitalized in the source files, should be 3dfxOGL.dll
- [ ] (maybe) Rework the netcode - currently it's very prone to being axed by NAT/firewall due to the stupid way ports get assigned
- [ ] (maybe) Fully reimplement ShineEng.dll in Rust
- [ ] (maybe) Fully reimplement RendOGL.dll in Rust
