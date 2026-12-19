# TODO

# General
- [ ] Things in [TODO_AI.md](./TODO_AI.md)
- [ ] Resolve or document Rust warnings
- [ ] Restructure/cleanup the codebase when things are relatively done to not have single-file behemots spanning XXk lines
- [ ] Port the game to run on macOS
- [ ] Port the game to run in a browser without massive artifacting (i.e. newer OpenGL or send a PR to implement misisng/broken features)
- [ ] Note down all the game releases and get ALL of them as properly dumped as possible (.BIN +.CUE dump since it's a DATA+AUDIO game disc)
- [ ] An unresearched curiosity is that this 2001 engine and game had VR support via its `interrack.dll` which implements an InterTrax tracker.

# ShineNative
## Implementation
- [ ] Dedicated server mode
- [x] Language selection (Game Options language selector, `Strings.ini`/`Interface.ini`/`credits.ini`/`Scripts` localization, and `Data/Localization/<Language>/` pack overrides)
- [x] OG blood splatter - on getting hit, on hitting enemy, onto nearby walls, when enemy is eviscerated... (`trigger_screen_blood` + `splatter_blood_nearby` across player/bot hits, gibs, explosions, and telefrags)
- [ ] Grenade launcher explosion
- [ ] IIRC grenade launcher projectile should generate smoke
- [x] OG inaccuracy - probably on a toggle decided by a server that switches between accurate shots and OG accuracy (Reversed `ServerFireHitscanAndSpawnImpact` `0x1011b060` + `w_pistol_hspread`/`vspread = 600`; added `WeaponRulesOverrides.og_inaccuracy` and `og_inaccuracy [0|1]` cvar.)
- [ ] All console commands, documented in `docs/CONSOLE-COMMANDS.md` - we currently only document native ones and not the OG missing ones
- [ ] Shadows - they're hella fucky even on the OG version though

## Bugs
- [x] Jumping and moving a tiny bit before landing and letting go of WSAD makes character "run" to the side for a small bit sometimes (Matched `ApplyPlayerGroundFriction` `0x10121710`: zeroed residual horizontal landing speed `<= 20.0` when `wish_xy == [0.0, 0.0]` on landing in `sim.rs`.)
- [x] Graphics a bunch of commits before a21a98e5d345057a5021015cbfb0670a31548263 got severely reduced, probably by removing the good renderer it guessed and using accurate textures - add a new ultra setting or something, denoting it's higher than original (Added `Ultra` World Detail preset `world_detail = 3` / `CurveSubdivisions = 1.0` + `lod_bias = 100.0` in `slv_geometry.rs`, `settings.rs`, `render.rs`, and `input.rs`.)
- [ ] Shooting out screens is one bullet only again instead of correct damage calc
- [x] Getting stuck in the wall on metal refinery is still a thing (Added bounded `box_solid` seam-unstuck nudge in `step_player_with_actors` in `sim.rs`.)
- [ ] AI does not give a shit about weapon cooldowns - they can fire shotguns really fast for example
- [ ] AI behavior isn't perfect
- [ ] Fall damage is missing
- [ ] Grenade launcher projectile physics are wrong
- [ ] Sonic does not render the expanding explosion on impact properly
- [ ] Swimming in The Metal Guards toxic watter is nonexistent it's treated as normal movement more or less
- [ ] Ladder in The Metal Guards water closer to spawn is invisible from one side
- [ ] On that 3th map the pool water level meeting the air seems to have acouple brown pixels that shouldn't be there
- [ ] On that 3th map the water animation is a bit off
- [ ] Jumping out of water shouldn't be possible
- [ ] 4th map (Archaic Future) has acid rendering in mildly different color from OG and the liquid ripples are probably stronger than original?
- [ ] Rocket launcher projectile does not debris on hit
- [ ] CTF flags kinda flicker, especially visible on the large top part (Used `GL_LEQUAL` + `glPolygonOffset(-1.0, -1.0)` on the `draw_loaded_flag` chrome overlay pass in `map_view/render.rs`.) - not good enough it looks the same
- [x] Bots instasnap arms up when firing instead of aiming weapon all the time, their weapon is lowered always unless they're shooting at the literal moment (Matched `PlayPlayerStandingWeaponAnim` `0x10115c00` and `PlayPlayerRunningWeaponAnim` `0x10115d40` in `bot_animation_slots` in `types.rs`.)
- [x] Weapon pickup does instant switch and is usable immediately I think it shows up slowly in the original as with a normal weapon switch (Matched `PickupWeaponItem` `0x1011a910` -> `SelectEntityNextWeapon` `0x1011ab90`: triggers `WeaponSwitchState::Holster` animation.)

## Notes
- [ ] Shooting out screens does audio which the OG game does not do, but it sounds good, decide whether to keep it, if so, note it in Liberties Taken section

# Shine.exe
- [ ] Fix missing [Input] crash - DMP is there
- [ ] Fix crash on loading up Requiem in MP - reimplemented RendOGL.dll should do it without explicitly fixing it in the og renderer
- [ ] Add normal OS-detected resolution modes, og game maxes out at 1600x1200 - maybe don't show 16-bit colors modes either :D
- [ ] Log everything to `Shine.log` currently networking logs are only in GUI console but not the actual log file... and some things possibly only in the ingame console???
- [ ] Looks like 3dfxogl.dll might be needed too and comes wrongly capitalized in the source files, should be 3dfxOGL.dll
- [ ] (maybe) Rework the netcode - currently it's very prone to being axed by NAT/firewall due to the stupid way ports get assigned
- [ ] (maybe) Fully reimplement ShineEng.dll in Rust
- [ ] (maybe) Fully reimplement RendOGL.dll in Rust
