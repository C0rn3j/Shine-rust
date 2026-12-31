<p align="center">
	<img src="logo.webp?raw=true" width="256" alt="HT:TG logo">
</p>

<p align="center">
	<b>Shine Rust</b>　// Revival of a forgotten game from 2001
</p>

<p align="center">
	<a href="https://c0rn3j.github.io/Shine-rust/progress.html">
		<img src="https://c0rn3j.github.io/Shine-rust/progress.svg" alt="High preset native demo match and DLL function naming progress"><br>
		Project progress: demo comparisons, reverse engineering and Rust implementation
	</a>
</p>

<p align="center">
	<a href="https://c0rn3j.github.io/Shine-rust/decomp/progress.html">
		<img src="https://c0rn3j.github.io/Shine-rust/decomp/progress.svg" alt="Matching C++ decompilation progress"><br>
		Decompilation progress: matched functions, code bytes, and translation units
	</a>
</p>

# About

Hired Team: Trial Gold (2001) is a game from my childhood - I didn't want it to be lost to the ether.

The game can be compared to Quake III Arena and Unreal Engine v1, just like the promotional materials for their "custom in-house engine say", mostly because New Media Generation (НЬЮ МЕДИА ДЖЕНЕРЕЙШН) seems to have stolen from Q2, Q3, and UE1, basing their Shine Engine off that.

The engine was only ever used for Hired Team - even though it was attempted to be licensed for Painkiller, though unsurprisingly they noticed that it's ["suspiciously similar to Quake 3 engine"](https://www.theastronauts.com/2014/08/ten-things-didnt-know-painkiller/) when they tried working with it.

This repo contains many things related to Shine/Hired Team, namely:

## ShineNative/ShineWeb
 * Completely [rebuilt game](https://github.com/C0rn3j/Shine-rust/releases) in 64-bit via SDL3, OpenGL 1.1 and OpenGL 3.3 Core (shim) in Rust, for Windows, Linux and macOS
   * This is WIP, not yet an authentic experience - see [TODO](./TODO.md)

The new `ShineNative`:
* Adds support for .webm Videos instead of .avi - the `convert-avi-to-webm.py` script saves 88MiB(36% of OG file size) total while visuals are practically the same
* Adds support for .7z(with .png inside) over the custom proprietary .stx format - the `convert-stx-to-7z.py` script saves 125MiB(26.5% of OG file size) losslessly
* Adds support for .7z over the .map files, - the `convert-map-to-7z.py` script saves 55MiB(9.3% of OG file size) losslessly

Liberties taken:
* Press `F3` in any game mode to toggle the map information and WASD controls panel. It starts hidden.
* The top-center match timer is always shown (counting up from `0:00` when no `TimeLimit` is set). Pass `--legacy` (or `SHINE_LEGACY=1`, or `?legacy` in `ShineWeb`) to restore strict OG parity.
* Main menu background and fog were made more high res
* Main menu spinning logo was fixed to render the fire correctly on all of its edges
* `give all` command sets 200/200 not 100/100 for health/armor
* Fix World Detail having inverted rule on long-range rendering, making Low render better than High at a distance (but not at short range)
* Added Save/Load (original game had a completely broken and hidden implementation of it)

## Modified Shine.exe
 * [Modified Shine.exe](https://github.com/C0rn3j/Shine-rust/releases) for the latest 2.20 patched copy of the game, which hooks into the C++ DLLs, and rewrites/patches portions of them in Rust, to implement various fixes
   * There's also debug modes for replacing `RendOGL.dll` and optionally even `ShineEng.dll` fully in Rust, which is only useful for development
   * This is highly inadvisable to use for multiplayer due to severe security issues(*some* of which are patched out by this project), but it *does* work with it
   * Since we hook the DLL and replace functions in-memory, this will likely trigger WDA should you play on a default Windows setup - add an exception for Shine.exe in the security settings, or make WDA and associates inert via defendnot
 * Rewritten [tooling](https://github.com/C0rn3j/Shine-rust/releases/tag/tools) for asset packing/unpacking and level editing

The modified `Shine.exe`
* Removes the check which requires an optical drive with an inserted disc that contains a HTT.EXE file
* Replaces the hardcoded `hiredteam.cm.ru` game server with a hardcoded `htt.rys.rs`
  * The official game registration server has been reimplemented in Python
* Plays CD music from Data/Music/track02.ogg - track08.ogg; get the files from [here](https://www.myabandonware.com/download/o9rp-hired-team-trial-gold)
  * Track 1 is the disc's actual game data, so any track 1 audio does not exist - the engine defines track 2 as the start too
* Plays videos from Data/Video, copy them there off the ISO
* Fixes a crash when finishing playing intronmg.avi
* Fixes a crash on launch related to a Sparks filter
* Fixes a crash on launch with OpenGL backend due to extension-list stack overflow
* Fixes two crashes with OpenGL backend - both could be triggered by loading Requiem of Revultion
* Fixes a crash when toggling the Bump map
* Limits generated UV sets to the space in each vertex and binds the DOT3
  normalization cube map with its correct target. `SHINE_FIX_BUMP_LAYERS=0`
  disables both changes. Look for `RendOGL bounded UV generation` in
  `shine-rust.log` to see which layout first needed the limit.
* Skips compiled array locks for three-texture batches and disables the
  tangent coordinate array on client unit 1 after bump drawing. Set
  `SHINE_FIX_BUMP_STATE=0` to compare with the previous build.
* Requests normals for world bump materials and separates packed base and
  lightmap coordinates where both passes use the first UV slot. Disable with
  `SHINE_FIX_BUMP_FORMAT=0`. For diagnosis, `SHINE_BUMP_BASE_ONLY=1` skips
  DOT3 lighting draws while retaining the base and subsequent material passes.
* Uses the extracted grayscale channel in row order when building bump normals.
  `SHINE_FIX_BUMP_HEIGHT=0` restores the DLL's original height grid fill.
* Corrects the texture coordinate stride in the original OpenGL bump passes.
  `SHINE_FIX_BUMP_STRIDE=0` restores the DLL's original behavior for comparison.
* Fixes ultrafast animations (like the ceiling fan on Enter) in singleplayer after exiting the initial spectator mode
  `SHINE_FIX_ROTATING_BRUSH_SPEED=0` restores the DLL's original behavior for comparison.
* Fixes security vulnerabilities related to chat formatting
* Fixes the `status` command - correctly shows active-player count and player-row output
* Overrides some functions to use our reimplemented Rust ones - this is an artefact of early RE and isn't really needed

## C++ decomp

1:1 C++ decomp of the original game - currently WIP and including ShineEng.dll, RendOGL.dll, RendD3D8.dll, and ShineMap.exe (v50 and v51) (TODO maybe include the VR tracker for fun or figure out the light gun)

RendD3D.dll is ignored as it is DX7 which was superseded by DX8 in later versions.

# Game files

To get the full game files, grab them off [myabandonware.com](https://www.myabandonware.com/game/hired-team-trial-gold-rdw#downloads).

# Hidden Easter Egg

If you want to look at peak 2001 humor and also where all the budget went, run this in the console:

```bash
Developer 3.1415927
sv_GameType sex
lev enter Deathmatch
bot Baster n=ManBot s=0 m=baster
bot Baster n=WomanBot s=0 m=cat
```

# AI Notice

This entire pet project is vibe coded.

Everything other than this README is almost certainly AI-generated information.
