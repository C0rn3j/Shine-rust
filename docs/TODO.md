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
- [ ] Grenade launcher projectile and possibly others can enter a teleporter in the OG game
- [x] Grenade launcher shell does instant bounce when on the floor triggering an avalanche of banshee sounds, implement OG bounce (Settled floor-resting grenades when vertical bounce speed `< 40` and gated `Hgrenb1a.wav`/`Hgrenb2a.wav` on `max_impact_speed > 40.0` in `player_loop.rs`.)
- [x] OG inaccuracy - probably on a toggle decided by a server that switches between accurate shots and OG accuracy (Reversed `ServerFireHitscanAndSpawnImpact` `0x1011b060` + `w_pistol_hspread`/`vspread = 600`; added `WeaponRulesOverrides.og_inaccuracy` and `og_inaccuracy [0|1]` cvar.)
- [x] All console commands, documented in a file (Documented in `docs/CONSOLE-COMMANDS.md`.)

## Bugs
- [x] Jumping and moving a tiny bit before landing and letting go of WSAD makes character "run" to the side for a small bit sometimes (Matched `ApplyPlayerGroundFriction` `0x10121710`: zeroed residual horizontal landing speed `<= 20.0` when `wish_xy == [0.0, 0.0]` on landing in `sim.rs`.)
- [x] Graphics a bunch of commits before a21a98e5d345057a5021015cbfb0670a31548263 got severely reduced, probably by removing the good renderer it guessed and using accurate textures - add a new ultra setting or something, denoting it's higher than original (Added `Ultra` World Detail preset `world_detail = 3` / `CurveSubdivisions = 1.0` + `lod_bias = 100.0` in `slv_geometry.rs`, `settings.rs`, `render.rs`, and `input.rs`.)
- [x] Shooting out screens is one bullet only again instead of correct damage calc (Verified in `InitializeBreakableOrMoverOnSpawn` `0x1006c8a0`: default `func_breakable` `inithealth` is `30.0`; `SingleRules.scr` sets Tactical `w_pistol_damage = 30` / `w_machinegun_damage = 50` (1-shot) vs Arcade `10` / `14` (3-shot).)
- [x] `give all` debug command does not give max health (200) and possibly max armor (200) - are those the actual max values from OG game? (Verified in `CmdGiveItem` `0x10140540`: OG `give all` only tops up health to `100` if `< 100` and does not grant armor; updated `console.rs` not to clamp `> 100` health down to `100`.)
- [x] Picking up armor at 197 armor does not bump it to 200 and ignores the pickup (Verified in `PickupArmorItem` `0x10119220`: all armor pickups cap at `200`; updated `item_armor_jacket` and `item_armor_combat` `max_armor` in `loader.rs` to `200`.)
- [x] Running out of SMG ammo doesn't switch to pistol - does OG game do that? (Verified in `SwitchToBestAvailableWeaponOnEmpty` `0x1011ad90`: OG plays `weapon/noammo.wav` and switches to the highest-index owned weapon with ammo; wired empty-ammo auto-switch for SMG and Elektra in `player_loop.rs`.)
- [x] Getting stuck in the wall on metal refinery is still a thing (Added bounded `box_solid` seam-unstuck nudge in `step_player_with_actors` in `sim.rs`.)
- [x] AI does not give a shit about weapon cooldowns - they can fire shotguns really fast for example (`bot.fire_cooldown` enforced in `sim.rs`)
- [x] Pickup respawn times likely do not match original (Matched `GetItemRespawnDurationById` `0x10064760`: armor `20s`, health/ammo/weapons `30s`, rocket launcher `10s`, supersonic `90s`, megahealth/powerups `120s`.)
- [x] Pickups likely do not match original values - weapon pickups & ammo pickups seem to give too much ammo (Matched `CItemDef` table in `loader.rs` and clamped to `CItemDef.field_0x40` max ammo in `player_loop.rs`.)
- [x] That one 3th map has shining lights through the walls (Added PVS cluster visibility check `clusters_visible_with_portals` to `dlights` surface projection in `map_view/render.rs`.)
- [ ] On that 3th map the water level meeting the air seems to have acouple brown pixels that shouldn't be there?
- [ ] 4th map (Archaic Future) has lava instead of the green sludge (Updated `lava_wall_preview` in `resource.rs` to match `LavaGreen01` `Form = 1` and parse `RgbGen 'Fixed'` green tint `[0.01, 1.0, 0.01, 1.0]`.) - It was not enough, reverse OG behavior and implement it
- [x] 4th map (Archaic Future) has a ceiling that rocket launcher hits is that normal... (Added `trace_world_sky_hit` in `sim.rs` so non-bouncing projectiles vanish silently on `SURF_SKY` ceilings in `player_loop.rs`.)
- [x] CTF flags kinda flicker, especially visible on the large top part (Used `GL_LEQUAL` + `glPolygonOffset(-1.0, -1.0)` on the `draw_loaded_flag` chrome overlay pass in `map_view/render.rs`.)
- [x] The mirror on Enter is screwed up (Moved portal pass after Pass 1+2 opaque/lightmap passes so walls occlude mirrors, restored mirror depth afterward, added `mirror_player` + firing anims, disabled backface cull on reflected SMD models, and included translucent/additive animated surfaces in portal reflections.)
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
