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

# About

Hired Team: Trial Gold (2001) is a game from my childhood - I didn't want it to be lost to the ether.


This repo [provides](https://github.com/C0rn3j/Shine-rust/releases) multiple things:
 * Completely rebuilt game in 64-bit via SDL3, OpenGL 1.1 and OpenGL 3.3 Core (shim) in Rust, for Windows, Linux and macOS
   * This is WIP, not yet an authentic experience
 * Modified `Shine.exe` for the latest 2.20 patched copy of the game, which hooks into the C++ DLLs, and rewrites/patches portions of them in Rust to implement various fixes
   * There's also debug modes for replacing `RendOGL.dll` and optionally even `ShineEng.dll` fully in Rust, which is only useful for development
   * This is highly inadvisable to use for multiplayer due to severe security issues(*some* of which are patched out by this project), but it *does* work with it
   * Since we hook the DLL and replace functions in-memory, this will likely trigger WDA should you play on a default Windows setup - add an exception for Shine.exe in the security settings, or make WDA and associates inert via defendnot
 * Rewritten [tooling](https://github.com/C0rn3j/Shine-rust/releases/tag/tools) for asset packing/unpacking and level editing

The modified `Shine.exe`:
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
  Check `shine-rust.log` for `RendOGL first bump UV draw` to confirm the pass ran.
  This does not enable missing NVIDIA extensions. Visual results on NVIDIA are unverified.
* Fixes security vulnerabilities related to chat formatting
* Fixes the `status` command - correctly shows active-player count and player-row output
* Overrides some functions to use our reimplemented Rust ones - this is an artefact of early RE and isn't really needed

The new `ShineNative`:
* Adds support for .webm Videos instead of .avi - the `convert-avi-to-webm.py` script saves 88MiB(36% of OG file size) total while visuals are practically the same
* Adds support for .7z(with .png inside) over the custom proprietary .stx format - the `convert-stx-to-7z.py` script saves 125MiB(26.5% of OG file size) losslessly
* Adds support for .7z over the .map files, - the `convert-map-to-7z.py` script saves 55MiB(9.3% of OG file size) losslessly

Liberties taken:
* Press `F3` in any game mode to toggle the map information and WASD controls panel. It starts hidden.
* Main menu background and fog were made more high res
* Main menu spinning logo was fixed to render the fire correctly on all of its edges
* `give all` command sets 200/200 not 100/100 for health/armor
* Fix World Detail having inverted rule on long-range rendering, making Low render better than High at a distance (but not at short range)

TODO: [here](./docs/TODO.md)

# Game files

To get the full game files, grab them off [myabandonware.com](https://www.myabandonware.com/game/hired-team-trial-gold-rdw#downloads).

# Hidden Easter Egg

If you want to look at peak 2001 humor and also where all the budget went, run this in Shine.exe:

```bash
Developer 3.1415927
sv_GameType sex
lev enter Deathmatch
bot Baster n=ManBot s=0 m=baster
bot Baster n=WomanBot s=0 m=cat
```

# AI Notice

This entire pet project is vibe coded.

Everything below this text is AI-generated information, so is any other documentation.

---

# Experimental Rust Shine.exe

The Windows build is a **32-bit launcher**, not a rewrite of the engine or game.
It is based on static inspection of `../Bin/Shine.exe`, SHA-256
`4b458184aadb529685f045264488f1f29af9c64719362ec6f36ee8eb277e37d7`.
It has been cross-compiled and its exports checked. One user-reported test
reached a match and exited using the CD-check replacement and with the
crashing intro video disabled; other configurations remain unverified. Keep
original files and test only on a separate copy of the installation.

## Build variants

Launcher variants (paths relative to this directory):

| Variant | Build command | Output |
| --- | --- | --- |
| Windows DLL-backed launcher | `cargo build --release --target i686-pc-windows-gnu --bin Shine` | `target/i686-pc-windows-gnu/release/Shine.exe` |
| Windows native scaffold | `cargo build --release --target x86_64-pc-windows-gnu --bin ShineNative` | `target/x86_64-pc-windows-gnu/release/ShineNative.exe` |
| Linux native scaffold | `cargo build --release --bin ShineNative` | `target/release/ShineNative` |

The standalone [ShineMap compiler scaffold](docs/ShineMap-compiler.md#rust-cli-scaffold)
builds with `cargo build --locked --release --bin ShineMap`. On GitHub, select
**Actions → Build ShineMap → Run workflow** to test and publish
`ShineMap-<target>` artifacts for Linux x86-64, Windows x86-64
(MSVC) and macOS ARM64. It checks classic `.map` syntax with `--check`,
previews BSP/VIS/LIGHT plans with `--dry-run` and can [edit objects in a copy
of a v50 SLV](docs/ShineMap-compiler.md#editing-objects-in-an-existing-v50-slv).
It can also [check for leaks](docs/ShineMap-compiler.md#checking-for-leaks)
and [export `.spt` portals](docs/ShineMap-compiler.md#exporting-visibility-portals)
from brush maps. [Compile a textured room](docs/ShineMap-compiler.md#compiling-a-textured-room)
with `+bsp` for ShineNative. Add [`+vis`](docs/ShineMap-compiler.md#compiling-visibility)
to calculate visibility and hearability, and [`+light`](docs/ShineMap-compiler.md#baking-lighting)
to bake lightmaps, switched styles and grid lighting.
With `--textures Data/Textures`, `+bsp` also reads rigid `map_model` meshes
from `Data/models` and lamp effects from `Data/Effectors`.
[Collision-only SLV exports](docs/ShineMap-compiler.md#exporting-world-collision)
support offline traces in ShineNative. They have no render surfaces and are
not playable.

The Windows builds above require the `i686-pc-windows-gnu` (`Shine.exe`) and `x86_64-pc-windows-gnu` (`ShineNative.exe`) Rust targets and MinGW toolchains.
`ShineNative.exe` dynamically loads 64-bit `SDL3.dll`; place it next to the
executable.
Linux needs the SDL3 shared library installed separately.
Building without `--bin` builds both binaries for the selected target. On
Linux, `Shine` is also an alias for the same native scaffold.

In the native Settings → Display panel, click either half of the resolution,
FOV or brightness row to decrease or increase it. VSync, map texture filtering,
static lightmaps, vertical FOV and approximate scene brightness are saved in
`$XDG_DATA_HOME/ShineNative/display.ini` (falling back to
`~/.local/share/ShineNative/display.ini`) or
`%LOCALAPPDATA%/ShineNative/display.ini` on Windows. The game installation and
original profile INIs are not modified. Fullscreen and the fixed windowed
resolution cycle remain session-only. Brightness is a blended scene overlay,
not gamma correction, and the texture filter covers map-owned textures rather
than every model texture. VSync changes depend on driver support.

The native Sound panel controls music and effects volume and mute; the left and
right halves of each volume row decrease and increase it. Settings are saved in
`audio.ini` alongside `display.ini`. Music disabled by startup options remains
disabled, and audio device selection is not implemented.

The native Controls panel saves mouse sensitivity, vertical inversion,
captured versus drag-to-look mouse mode and movement/jump/fly-down keys in
`controls.ini` alongside the display preferences. Select **Movement keys**,
click an action, then press a letter or Space (Escape cancels); assigning an
already-bound key swaps the two actions. Other key bindings, mouse buttons and
raw-input selection are not implemented.

The DLL-backed launcher still loads the original game DLLs and patches
selected calls; it is not a standalone engine. The Windows native scaffold
does not require game DLLs, but does import Windows system/runtime DLLs. It is
a console executable; run it from a terminal to see its diagnostic.
The experimental engine reads `Profiles.ini` using a limited ordinary-text
parser, selects the profile filename (default `Shine.ini`), reads that profile
using the same limited parser, initializes command-line state, and constructs
an owned application model. It models the start of
application initialization, then probes CPU signature and feature bits and
calibrates a native timer, then models video variable registration and directory
configuration, dispatches ordinary arguments and reads the render-device
setting. It models input-state clearing, random seeding and initial name-table
setup and loads supported localization and profile-list entries. It stops at network mode selection
(or game protocol initialization when the raw Windows command line disables TCP),
or earlier for `-help`, an input binding, or unsupported localization data.
Only simple ASCII profile filenames are supported. Unsupported records and read errors stop early; the
configuration parser and engine startup are not complete or DLL-equivalent.

### Experimental Rust renderer

Set `SHINE_RUST_RENDERER=1` on the Windows DLL-backed launcher to select the
initial renderer scaffold in `src/rendogl/`. It intercepts the two known
engine renderer-loader call sites and skips the launcher's original renderer
patches, so those paths do not load or require `RendOGL.dll`. Hook installation
fails closed if the expected engine instructions are not present. This also
supersedes `SHINE_TRACE_RENDER` and blocks other renderer selections at those
sites. The rest of the original engine DLLs are still required.

The experimental renderer object and vtable are incomplete and may abort on
unsupported calls. The original renderer remains the default; unset
`SHINE_RUST_RENDERER` to use it. Other loader paths and behavior without the
original DLL have not been comprehensively verified.

For incremental development, `SHINE_RUST_RENDERER_TRAP=1` together with
`SHINE_RUST_RENDERER=1` and `SHINE_RUST_RENDERER_UNSAFE_RETURN=0` builds an experimental renderer object, publishes
placeholder registry addresses, and invokes initialization slot +0x2c. It
probes a hidden temporary GL window and deliberately terminates rather than
returning the incomplete renderer to the engine. Registry contents and most
vtable entries are not implemented. Test only with a disposable copy of the game.

For a deliberately unsafe engine-integration experiment, set
`SHINE_RUST_RENDERER=1`. The Rust renderer remains opt-in; its
`SHINE_RUST_RENDERER_UNSAFE_RETURN` behavior is now enabled by default when
selected. Set that switch to `0` to disable the return path. This
attempts to keep a visible window/context and return the incomplete renderer
to the engine. Its frame slots include an experimental scene preview;
most slots and registries are missing and an unsupported virtual call aborts.
The abort log reports the missing vtable byte offset (for example `+0x100`);
the model-load callback has a separate generic abort. This is diagnostic only,
not an implementation of the missing method.

ShineNative approximates the Enter map's proximity-operated sliding doors and
triggered lift, including their moving BSP collision. Door activation range,
waiting time and obstruction behavior are preview approximations, not verified
original game logic; other door types and triggers may not work. Automatic
doors play the default start WAV when opening begins, loop the movement WAV
while opening and closing, and play the end WAV when closing finishes. The
preview coalesces door panels and does not provide positional audio or per-door
sound configuration.
Static analysis of the selected `ShineEng.dll` finds the same start and run
sound fields used for both directions (`0x10070330`, `0x10070500`) and the
same stop sound field used at both endpoints (`0x100706e0`, `0x10070850`).
The extracted Enter doors specify no sound overrides; with the default
`g_usedefaultMGMsounds=1`, initialization (`0x1006f970`) selects
`fast_platf_start.wav`, `fast_platf_go.wav`, and `fast_platf_end.wav`.
In the original-game `captures/shine-rust.log` recording, two door cycles
dispatched `start` only at opening and `end` only after closing, with `go`
during each movement. This client-side observation is narrower than the
server-side static call paths above; the cause of the difference is unresolved.
Console-variable overrides and positional mixing can change the audible result.

The experimental SLV geometry preview displays static lightmaps by default;
set `SHINE_SLV_LIGHTMAP_PREVIEW=0` to disable them. It uses fixed shift zero
and RGB order, not the original runtime settings. The preview also attempts
direct archive-image wall materials, limited opaque single-map scripts, and
the common `$lightmap` followed by `DST_COLOR ZERO` diffuse-layer pattern,
limited static, alpha-blended environment overlays drawn per frame, and the
shipped `TransHole` alpha-tested diffuse/lightmap pattern.
The recognized cutout forms include the extracted `T00/PORTAL` material;
actual portal rendering is still unsupported.
Accepted scripted base layers use white identity color instead of tinting their
diffuse textures by SLV vertex colors; direct-image fallback color remains an
approximation.
Unrecognized Win32 wall scripts now use the same approximate first ordinary
texture and coarse blend fallback as ShineNative, skipping special `$` maps.
Missing environment overlays are omitted instead of hiding the base texture.
This does not implement reflections or general script evaluation; fallback
blending, lighting, and Win32 appearance remain unverified in-game.
Recognized light-flow walls also use a vertical alpha fade in Win32. Connected
surfaces with the same effector share an estimated maximum height; unlike the
native approximation, this grouping does not distinguish moving brushes.
The recognized Enter lava script uses its orange tint and approximate animated
texture-coordinate distortion in Win32. It also uses the native 30 Hz procedural
lava approximation in a separate texture when its source and procedure assets
load; otherwise it falls back to the static texture. This is not the original
water simulation, and timing and appearance remain unverified in-game.
The exact zero-alpha `T00/CLIP` script is omitted from the preview instead of
being drawn as an opaque fallback; portal and original depth behavior remain
unimplemented.
One unlit fixed-alpha glass script is drawn after opaque geometry with
approximate back-to-front surface sorting; intersecting surfaces, portal
effects and other transparent scripts remain unsupported. Scene models drawn
after the wall preview are not correctly composited through the glass.
For a limited fixed-flare script, the wall layers render without the flare;
the omitted effect is logged.
Separately, ShineNative approximates recognized fixed-color `LensFlareN06` and
`LensFlareN07` wall flares with a depth-tested `lens/6` billboard. Its size is
estimated from the surface, and it does not reproduce the original visibility
trace, animation, or other flare types. This preview has not been visually
validated against the original renderer.
Sky materials use their script-selected skybox textures and a scrolling,
color-graded cloud ceiling, behind depth-masked map sky surfaces. This is an
approximation: face orientation, cloud projection and visual appearance have
not been verified in-game; the gradient is approximate and additional cloud layers and lightning
are not implemented.
ShineNative evaluates the observed `VertDecay` lightflow materials per vertex
using the original callback's Z-based fade and script parameters. Connected
surfaces sharing an effector and mover share a maximum Z, approximating the
original visibility-dependent render batches; grouping is not yet equivalent.
Translucent walls
draw after opaque pickups, but remain in map order and may blend incorrectly
when they overlap. This behavior has not been visually verified in-game.
Some lightmapped numbered wall sequences animate using the scene clock. Missing
frames fall back to the original base texture or the first available frame;
their time slots remain in the sequence. Timing and the separate animated draw
pass are experimental; unsupported layers still prevent
recognition. The monitor form retains its approximate environment overlay.
The observed unlit additive jump-arrow sequence also uses a separate preview
pass; its ordering relative to glass and models is approximate and unverified.
The observed `LightingN17` sequence uses the same pass, without its portal
blend or map-compiler lighting effects.
The `LightingN04` preview draws its additive environment layer over a black
base with approximate position- and time-dependent texture turbulence.

Set `SHINE_SMD_SKELETON=1` to replace supported SMD player entity meshes with a
debug bone-and-joint visualization. The filter uses the shipped `players/`
model directory; pickups and menu models remain meshes. It is an approximate static hierarchy,
not the animated pose; unsupported hierarchies fall back to the mesh and are
logged. It only applies to entities already submitted to the Rust renderer.
With that switch unset, supported player meshes use an approximate rigid
pose, animated where the experimental path supports it. When all populated bones agree on a material for the entity's
global selection, the preview uses that material; otherwise it falls back to
the first common material. Per-bone overrides, joint blending, full animation and
dynamic lighting are not implemented. Models may have seams and this path
has not been visually verified.
First-person hand/weapon entities are drawn in a separate depth pass. Supported
weapon models can use experimental interpolated rigid animation from submitted
entity action slots. The first is treated as the base pose; later modes 0, 1,
5, 6 and 7 use bounded rigid layering. Mode-6 weapon starts support bounded
slot selection and earlier-duration clearing; callback-triggered starts are
restricted to slot 1.
Other cases use an approximate
static pose. Elektra can load its same-basename SMS animation when its SMA is
absent; this fallback has not been tested in-game. The earlier discrete version worked on several weapons in-game;
the interpolated version has not yet been verified. Per-bone materials,
weighted joints and accurate muzzle flashes are not yet implemented. Player
models resolve simple `FileAlias` bone names such as `Weapon`. A bounded,
unverified preview draws loaded `hands/` weapons on supported animated or
rigid static player poses; material selection and flash effects are approximate.
For supported animated player poses it also applies bounded per-bone aim
rotations from the submitted entity; this has not been verified in game.
An approximate bind-pose fallback applies those rotations to the body and
attached weapon when animation evaluation is unavailable.
The experimental player path includes the selected running-weapon transition
and repeat layers. The bounded two-phase firing layers and six table-driven
death animations with final-frame corpse poses are enabled by default. Set
`SHINE_EXPERIMENT_PLAYER_FIRE=0` or `SHINE_EXPERIMENT_PLAYER_DEATH=0` to disable
the respective preview. Callback timing and some poses remain approximate. Death callbacks, camera
effects, respawn transitions and in-game appearance remain unverified.
Animation completion dispatch skips and logs a callback if its published
pointer no longer matches the one registered at action start. This avoids an
observed invalid-pointer crash but can omit legitimate callback replacements.
The experimental Win32 world and model passes share a 16,384-unit far plane
and depth projection; the previous model-only 4,096-unit cutoff is removed.
In-game distance and depth behavior still need verification.

The experimental player rigid-pose path is enabled by default; set
`SHINE_SMD_PLAYER_ANIMATION=0` to disable it. It accepts narrow looping and callback-driven transition shapes seen
in a prior trace, including a `running_legs` transition in slot 3. That
transition now uses a bounded mode-7 blend over the base pose. The observed
standing-weapon actions can also use an additive upper-body layer. Firing and
other upper-body starts and blend modes remain unsupported and may leave the player static.
This blend is not yet verified in-game. Models without a same-named SMA can load the
bounded action-only shared SMS named by their `FileAnim` descriptor. The experiment
changes action-start responses and has not been
verified in-game. The player skeleton debug
view remains static and takes precedence when enabled.
Known shipped muzzle-flash bone triangles are omitted rather than drawn as
opaque gun geometry; they will not appear when firing.
Shipped first-person weapon actions have an experimental bidirectional action and
frame-event path; other action types remain unsupported. Pistol shooting and
SMG switching were previously confirmed, but the animated pose path is new.
For diagnostics, set `SHINE_TRACE_SMD_ACTIONS=1` to log bounded action calls.
The overlay is approximate and has not been runtime-verified.
`NoLightmap` scripts skip the preview lightmap pass. Other scripted effectors, special surfaces and dynamic lighting
remain unsupported. Some accepted material settings are approximated because
the preview does not implement culling, mipmaps, or dynamic effects. The user reported the earlier preview worked; these
subsequent changes have not been independently runtime-verified.
When `vid_fullscreen` is enabled, the Rust renderer requests a fullscreen
display-mode switch by default and restores the previous mode on shutdown.
Set `SHINE_RUST_RENDERER_BORDERLESS=1` to use a borderless window at the
current desktop resolution instead, without changing the display mode. Wine or
the desktop compositor may emulate or restrict fullscreen mode switches.
Slot `+0x54` reads the original initialized flag at object offset `+0x4398`.
It remains zero because retaining a GL context is not full renderer startup;
the engine may therefore stop or take another path before reaching a frame.
Slot `+0x38` returns the factory-initialized value `4`, whose meaning is unknown.
Slot `+0xac` has an experimental simple archive-texture path with owned records,
alpha data and GL objects. Startup also publishes the three default texture
records. Simple image suffixes such as `.tga` are stripped for archive lookup.
The implementation uses linear non-mipmapped uploads and does not
reproduce all original conversion, fallback, resource reset or shutdown behavior;
unsupported names, formats, failures or wrong-thread calls abort instead of
returning a fabricated registry index.
Slot `+0xf4` logs the bounded effector request and aborts. For the observed
`Cursor` request it first validates the supported shipped script and attempts
to decode and register its texture; engine-visible material records and the
full effector compiler are not yet implemented.
It may crash, corrupt rendering, or damage game data; use a disposable game
copy and Wine prefix, not valuable saves or settings. Fullscreen, reset,
resource ownership, and orderly shutdown are not implemented. A visible
window or an engine frame is not guaranteed.

`python3 scripts/test-rust-renderer.py` checks hook installation in a
disposable Wine directory without `RendOGL.dll`; it does not start the engine.
`python3 scripts/test-renderer-textures.py` separately compares sampled texture
dimension rounding against the selected original DLL under Wine; it does not
test rendering or run when the scaffold is selected normally.

On a graphical Wine desktop, `python3 scripts/test-rust-renderer-trap.py --visible`
also shows an isolated 800x600 window for up to three seconds, verifies a diagnostic
quad's pixels, and presents an animated quad using repeated `SwapBuffers`. This
uses a disposable directory and synthetic engine callbacks; it does not render
the game or change the display mode. Without `--visible`, the script remains
headless-safe and accepts window creation failure.

## Experimental native startup

Set `SHINE_RUST_ENGINE=1` on the Windows `Shine.exe` to select the built-in
engine startup instead of loading `ShineEng.dll`. This takes precedence over
DLL oracle and hook modes. The launcher writes diagnostics to `shine-rust.log`
and aborts at the first unimplemented operation; it cannot start the game yet.
Only the exact value `1` enables it. Existing engine and renderer hooks are not
installed in this mode. `SHINE_RUST_RENDERER` does not make this scaffold
playable.

The native Linux and Windows scaffolds use the same Rust startup path. The
Linux executable needs neither Wine nor game DLLs, but still depends on normal
Linux system libraries. Each attempts the beginning of `RunShineEngine`, makes a native
allocation for the first 0x9c-byte profile object, reads `Profiles.ini` from
the working directory, reads the selected profile, processes arguments, and
captures the working directory in an owned application model. The model uses
console diagnostics rather than the original Win32 log window and is not an
ABI-compatible engine object. The initial app-initializer model restores the
original argument list and models a package-registration call that reaches a
return-zero stub; it does not open an archive or reproduce the original log
header. The CPU probe models only the
legacy signature mask and MMX/SSE flags. The timer calibration uses a 100 ms
RDTSC sample and Rust's monotonic clock, with extra failure guards; it is not
verified against the DLL's Windows performance counter. A startup-only owned
registry handles the ten video variables and simple `[Screen]` overrides;
unsupported numeric formats fail explicitly. It is not the DLL registry ABI
and its floating-point conversion has not been verified against the DLL.
Startup then models directory defaults, dispatches ordinary arguments, reads
device settings (default `auto`), and clears native-owned input state. After
system setup it seeds an owned MSVCRT-style random generator; this does not seed
the host CRT and has not been compared against the DLL's runtime. It stops
after loading the supported language section in `Strings.ini` and `[Users]`
in `Profiles.ini`, and models command-callback registration before console
initialization, where it models bounded console configuration, buffers,
approximate timestamps and console-variable registrations, followed by an owned
command buffer, gameplay-command metadata, bounded game-variable registrations,
zeroed server-slot storage, a global buffer, and the initial network mode.
These models and the name table are not
ABI-compatible or verified against the DLL runtime. Unsupported localization
data, a configured input binding or `-help` stops
earlier because their stateful handlers are not implemented. It does not load
game assets, create a window, or run the game. It is a startup scaffold, not
a playable port. The Windows DLL-backed launcher uses the raw ANSI WinMain
command line and the engine's splitting rules; standalone native executables
use host-parsed arguments converted lossily to UTF-8 instead.

The allocation wrapper is only modeled: zero size skips the callback, while
nonzero size delegates to it. Native storage uses a Rust allocation rather than
the original engine allocator, and is not verified against its heap, failure,
or lifetime semantics. More startup, platform, rendering, and game code must be
ported before either native executable can proceed.

`cargo test` tests both Linux entry points. After cross-building, run
`python3 scripts/test-native-windows.py` to exercise the Windows scaffold
under Wine in a temporary directory without game DLLs.
`python3 scripts/test-rust-engine.py` checks the toggle and logged failure in
the normal Windows launcher without any game DLLs.

For Ghidra inventory exports and Rust replacement tracking, see
[`progress/README.md`](progress/README.md).

Five selected networking helper call sites use default-on Rust replacements;
set `SHINE_REPLACE_NETWORK_HELPERS=0` to retain the original calls. They
cover reliable-channel decisions and the client-port base, not the handshake
or NAT traversal. DLL comparisons and Wine installation/opt-out tests passed;
interactive multiplayer has not yet been tested with these replacements.
See `docs/NETWORK-RE.md` for exact sites and limitations.

The Winsock per-peer port scanner is also replaced by default at its driver
vtable slot. Use `SHINE_REPLACE_NETWORK_PORT_SCAN=0` to keep that slot original.
Its DLL oracle and installed-slot tests use mock bind callbacks; real network
and interactive multiplayer behavior remain unverified.

`SHINE_REPLACE_STARTUP_OPTIONS=0` opts out of a sampled-DLL-checked Rust
replacement for eleven known direct option lookup call sites. It does not replace
engine startup or indirect option lookup calls. The comparison and installation
were tested under Wine, and the user reported that the build launched and
worked in-game. Individual option paths remain unverified.

The shared size-buffer initializer is default-on at four guarded direct call
sites; set `SHINE_REPLACE_SIZE_BUFFER_INIT=0` to keep the DLL implementation.
Its mock-allocator oracle and installation are tested under Wine; this new
batch has not yet been tested interactively.

The configuration pointer-array constructor has a default-on replacement at
five guarded call sites; set `SHINE_REPLACE_POINTER_ARRAY_CONSTRUCT=0` to
disable it. Wine tests cover normal and mock allocator-failure paths, not
allocator exceptions or interactive game behavior.

Four startup configuration string lookups use a default-on Rust bridge; set
`SHINE_REPLACE_STARTUP_CONFIG_STRING=0` to disable it. The bridge uses the Rust
key lookup when enabled, or the DLL otherwise. Synthetic DLL comparisons and Wine hook
installation passed; interactive testing is pending.

Configuration section lookup is default-on at six guarded direct call sites;
set `SHINE_REPLACE_CONFIG_SECTION=0` to disable it. Synthetic DLL comparisons
and downstream key-lookup tests passed in Wine. Concurrent mutations,
indirect calls, and interactive behavior remain unverified.

Configuration key lookup is also default-on, with
`SHINE_REPLACE_CONFIG_KEY=0` as its opt-out. It uses the Rust section lookup
when enabled and otherwise falls back to the DLL. Synthetic DLL comparison
and installation checks passed, and the user reported the game loaded and
worked with that build. Untested paths remain.

Configuration enumeration is default-on at four startup call sites; use
`SHINE_REPLACE_CONFIG_ENUM=0` to disable it. DLL comparisons and Wine
installation checks passed; callback mutations and interactive startup with
this new batch have not yet been verified.

The integer configuration getter is default-on at five console initialization
call sites; `SHINE_REPLACE_CONFIG_INTEGER=0` opts out. String lookup and numeric
conversion still use engine functions. DLL comparison and Wine installation
checks passed; other callers and interactive testing remain outstanding.

Three more startup call sites use default-on Rust replacements: float config
lookup (`SHINE_REPLACE_CONFIG_FLOAT=0`), console-variable string lookup
(`SHINE_REPLACE_CVAR_STRING=0`), and command-name search
(`SHINE_REPLACE_COMMAND_LOOKUP=0`). DLL comparisons and Wine installation
checks passed; other callers and interactive behavior remain unverified.

Console-variable list search is default-on at registration and string-lookup
call sites (`SHINE_REPLACE_CVAR_FIND=0` opts out). Configuration-saving section
enumeration is also default-on at its known caller
(`SHINE_REPLACE_CONFIG_SECTION_ENUM=0`). Synthetic DLL comparisons and Wine
installation/individual opt-out checks passed; gameplay and actual saves
with these replacements remain unverified.

The startup buffer-clear and object-clear helpers are enabled at four selected
call sites by default after DLL identity, instruction-byte and sampled oracle
checks. Set `SHINE_REPLACE_STARTUP_CLEARS=0` to keep those original calls.
Other or indirect call sites continue to use the DLL. This has not yet been
tested in an interactive game session.

Input-binding token helpers are also guarded and enabled at six selected call
sites by default. Set `SHINE_REPLACE_INPUT_TOKENS=0` to disable them. They
preserve the original signed-byte rules and malformed-input overrun hazard.
Their portable behavior lives in `src/input_tokens.rs`; Windows ABI wrappers
remain in the launcher.

Script whitespace/character skipping is enabled at nine selected call sites;
set `SHINE_REPLACE_SCRIPT_SKIP=0` to retain the original. The user reported
that a build with this batch worked in an interactive game session.

Client vector-record initialization is enabled at two guarded call sites;
`SHINE_REPLACE_VECTOR_RECORD=0` retains the original calls. This latest batch
has not yet been tested interactively.

The 0x5c-byte record initializer is enabled at four guarded sites; set
`SHINE_REPLACE_RECORD_5C=0` to disable it. Its implementation is in the
portable library `src/record.rs`; run its Linux host tests with
`cargo test --lib`. The launcher itself remains Windows-only. This newest
batch has not yet been tested interactively.

`python3 scripts/test-format-fix.py` checks installation and exercises the
compiled wrappers and logger bridge under Wine with percent sequences and long
input. It also executes the actual patched client parser on synthetic received
messages with mocked drivers. This is not a multiplayer test or a complete audit
of every engine formatting call. The parser's earlier fixed-size text expansion
and unchecked message reading, other unbounded format operations, and unknown
paths remain; do not assume an untrusted public server is safe.

The launcher has an experimental folder-music backend. Place Ogg Vorbis files
at `Data/Music/track02.ogg` through `track08.ogg` in the game directory
(alongside `Bin`); track 1 is not used. Missing tracks are skipped when
requested, although random gameplay selection can still choose a missing track.
The backend uses `s_CDVolume` and the existing `cd` controls. Set
`SHINE_FOLDER_MUSIC=0` to use the original CD implementation. It modifies the
verified engine in memory, not on disk. Hook installation has been tested in
Wine; actual audio output and interactive gameplay have not yet been verified.
Tracks are decoded fully into memory.

The renderer fix is enabled by default for the original `RendOGL.dll` with
SHA-256 `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`.
The launcher loads the renderer early and patches its extension logging loop in
memory; no DLL is modified on disk. Set `SHINE_FIX_GL_EXTENSIONS=0` to disable
it. Other renderer versions are left unchanged and a failure is logged.
The supplied `RendOGL_bugfix.dll` instead jumps over the logging loop entirely;
the launcher replacement logs each space-separated extension without a fixed
stack buffer. This addresses that particular overflow, not other renderer bugs.

The default-on `SHINE_FIX_SPARKS_DEP` compatibility patch marks one 4 KiB
page of the selected renderer executable and writable in memory. The original
DLL stores two self-modifying sparks filter loops on that data page. A Windows
dump showed the page non-executable and the reported crash at one loop's entry,
consistent with DEP; the original exception access type was not captured.
The launcher verifies the DLL hash and relocation-independent entry bytes first.
The page remains writable and executable for the process lifetime, weakening
DEP for that page. Set `SHINE_FIX_SPARKS_DEP=0` to disable the patch. Failure
is logged and the game continues without it; no DLL file is changed. Native
Windows gameplay verification is still required.

The default-on `SHINE_FIX_STATUS` patch corrects the `status` player count
and output arguments and avoids reinterpreting local status text as a format.
It uses the engine's active-connection counter, which may have different
semantics from a count of fully joined players. Set `SHINE_FIX_STATUS=0` to
retain the original behavior. The launcher checks the engine hash and expected
instructions, and exits if the enabled fix cannot be installed. No DLL is
modified on disk. `python3 scripts/test-status-fix.py` exercises the real DLL
handler in Wine with mocked local output and synthetic remote message buffers;
interactive multiplayer remains untested.

The default-on `SHINE_FIX_DATAGRAM_SOURCE` guard makes a per-client datagram
from a different IP address an ignored message instead of a socket failure that
drops that client. Set it to `0` to restore the original behavior. It patches
the verified engine in memory only. `python3 scripts/test-datagram-source.py`
tests the actual DLL with a synthetic receive driver; this does not exercise a
live match or address same-IP port changes and malformed message payloads.

The default-on `SHINE_FIX_FORMAT_STRINGS` protection applies only to the
selected `ShineEng.dll` hash. It redirects identified player and bot chat send
calls and already-formatted console, notification, auxiliary-output and log
forwarding calls through bounded literal formats. A bridge also fixes the
logger's formatted-text forwarding and the client parser's type-4 received
message output. Text longer than the destination buffer is
truncated on these paths. Set `SHINE_FIX_FORMAT_STRINGS=0` only for diagnosis:
this restores vulnerable behavior. If enabled and the engine hash or expected
instructions do not match, the launcher exits rather than running without the
protection. The DLL is not modified on disk.

## Build

GitHub Actions builds the 32-bit Windows launcher on every push and pull
request. Download `Shine.exe` from the `Shine-windows-i686` artifact on the
corresponding workflow run. The artifact does not include game files.

Install Rust's `i686-pc-windows-gnu` target and a matching i686 MinGW GCC
toolchain, then:

```text
cargo build --release --target i686-pc-windows-gnu
```

On Arch, `mingw-w64-gcc` provides the linker; the `extra/rust` package
alone does not provide the Windows standard library. One way to obtain that
target is a separate rustup-managed toolchain with
`rustup target add i686-pc-windows-gnu`.

Inspect the resulting `target/i686-pc-windows-gnu/release/Shine.exe` with
`objdump -p` or `dumpbin /exports`: it must export `EXEget_hInstance` @1,
`EXEget_lpCmdLine` @2 and `EXEget_nCmdShow` @3 with those exact names. The
engine imports the executable by **Shine.exe**, so do not rename the binary.
The `.def` file and build script target the GNU toolchain, not MSVC.

Copy it into the `Bin` directory of a **separate game copy** after preserving
the original. Run it from the same working directory as the original: the
launcher deliberately does not change it. Like the original, this loads native
game DLLs and runs their code; use a trusted installation and an isolated
environment. Normal Windows DLL search rules apply.

## Logging and limitations

`shine-rust.log` is appended in the current working directory. It records
process ID, local date and time with milliseconds, executable and engine paths, module addresses, WinMain
command-line bytes, startup show value, DLL loading errors and callback counts
before and after the engine call. Command lines can contain sensitive data;
review the log before sharing. If the working directory is not writable,
logging silently fails. A crash or process termination inside the DLL can
prevent the final message; the last flushed line still shows progress.

### Optional sound-effect tracing

Set `SHINE_TRACE_SOUND=1` before launching the 32-bit Windows `Shine.exe`
replacement (for example, `SHINE_TRACE_SOUND=1 wine Shine.exe`). Unset it or
set it to `0` to disable tracing. The hook appends `sound dispatch` lines with
the sound registry index and name to `shine-rust.log` in the working directory.
It instruments the original engine's loaded-effect dispatch, after its backend
and data checks. This records dispatch attempts, not proof of audible output;
effects bypassing that path, music, and engine-side sound-control operations
are not covered. Names are limited to the engine's 64-byte registry field.

The hook requires the selected `ShineEng.dll` SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`,
matching in-memory instructions and FXSAVE support. On mismatch it logs the
failure and continues without tracing. It patches memory only; the hash checks
the on-disk DLL and does not verify all loaded memory. Frequent sound events
may produce a large log or affect timing. This does not apply to ShineNative.

### Optional startup interception

Set `SHINE_TRACE_INIT=1` in the environment before launching to install an
experimental in-memory hook. For example, from Windows `cmd.exe`:

```bat
set SHINE_TRACE_INIT=1
Shine.exe
```

In a Wine shell use `SHINE_TRACE_INIT=1 wine Shine.exe`. Unset it or use `0`
for the normal unmodified path. No game files are patched on disk. The hook
only installs when the loaded DLL's on-disk SHA-256 matches
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
and the five in-memory call-site bytes match the expected instructions.
Failure is logged and execution continues without the hook. This disk hash
is not a full verification of all loaded memory and assumes the DLL is not
replaced between load and hashing.

The hook replaces one direct call at RVA `0x14996e`, from `ShineRun` to the
internal routine at RVA `0x13df70`. It logs the parsed startup arguments then
calls the original routine and logs its return if it returns. The arguments
may contain private data. This does not trace the entire initialization
sequence or intercept other callers of that routine. The five-byte code patch
is installed after DLL initialization, before `ShineRun`; it does not suspend
threads and assumes no other thread is executing this call site at that time.
The user reported a normal game exit with the startup hook enabled. There is
no general-purpose hook manager yet; add each replacement only
after identifying its ABI, shared state and callers. Test in an isolated copy.

The same switch also enables a separate vtable-slot hook for
`CRealShineApp::mfInitialize`. It verifies slot RVA `0x15c88c` points to
engine RVA `0x13cc30`, then replaces that pointer in memory. The wrapper logs
the application `this` pointer, the raw dedicated-mode flag, and the incoming
`argc`/`argv`; it forwards using the x86 MSVC `thiscall` ABI and logs when
initialization returns. This does not capture every initialization call or
observe DLL load-time initialization. It changes a shared vtable slot and
assumes no other thread uses it while it is being patched. The original slot
is used for forwarding, but remains redirected until process exit.
In a user-reported run, this hook entered and returned, and the engine
subsequently exited. Other launch modes and DLL versions remain untested.

### Default CD-check replacement

By default the launcher redirects the engine's startup call at RVA
`0x13ce6f` to a Rust function that logs and returns without checking the disc.
The original routine at RVA `0x13d370` enumerates CD-ROM drives and looks
for `htt.exe`; this replacement does not emulate its drive probing. The same
DLL hash and call-site byte checks apply. No file is patched on disk. This is
a single call-site replacement, not proof there are no other disc checks.
It is independent of `SHINE_TRACE_INIT` and has been exercised in the
user-reported match test. Set `SHINE_SKIP_CD_CHECK=0` to use the original.

### Optional renderer-load tracing

Set `SHINE_TRACE_RENDER=1` to intercept the two known calls to the selected
engine's renderer loader. The log records the selector (such as
`RendOGL.auto`), the `this` pointer, six raw arguments including the
engine-interface pointer, the returned renderer object, and the loaded
`RendOGL.dll` path and base if present. Most argument meanings are not yet
established. Each call site is independently checked against the baseline hash
and expected bytes; a rejected hook leaves that call unchanged.

This traces renderer loading, not individual OpenGL calls or all game functions.
The loader may modify the selector string; it is logged before forwarding.
Logging affects timing and may expose paths and other details. The wrapper has
been exercised in one user-reported OpenGL startup. It does not force OpenGL: configure the game
to use its OpenGL renderer. Existing `ShineLog.txt` also contains the engine's
own subsystem initialization and OpenGL capability messages.

For an additional raw snapshot, set `SHINE_TRACE_RENDER_DETAIL=1` alongside
`SHINE_TRACE_RENDER=1`. The hook attempts to read 0xc8 bytes at the supplied
interface before and after the original loader and 16 bytes at its returned
address. Reads use `ReadProcessMemory` and failures are logged. These are
snapshots at the loader boundary, not a trace of virtual calls or proof that
every returned object has the same layout. Pointer values and other process
details appear in the log; share it only if appropriate. This option has not
yet been validated in an interactive game run.

### Experimental parser comparison

Set `SHINE_COMPARE_RENDER_PARSER=1` to compare a Rust implementation of the
engine's renderer-selection parser with the original after loading the DLL,
before starting the game. It checks the baseline DLL's disk hash and parser
entry bytes, then calls both implementations on 73 ASCII inputs, including
empty fields, case variations, unknown names, multiple dots, and field lengths
through 31 bytes. It compares all 68 record bytes and surrounding canaries.
Results or a failure are written to the launcher log; a failure does not stop
startup. The test invokes original DLL code and is not a sandbox.

This comparison switch does not itself redirect a game call. The parser
replacement below is separately enabled by default; set
`SHINE_REPLACE_RENDER_PARSER=0` to compare while keeping the original call.
The comparison covers only
disjoint valid buffers and fitting fields; the original has unchecked copies.
It does not establish behavior for overlapping buffers, non-ASCII strings,
overlong input, or all possible game states. One user-reported run passed the
73-case comparison.

The parser replacement is **enabled by default**. The launcher runs the
comparison and, only if it passes, redirects the direct call at engine RVA
`0x263c3` to Rust. Set `SHINE_REPLACE_RENDER_PARSER=0` to force the original;
`1` explicitly enables the default. Other values also disable it. The call
bytes and engine disk hash are checked before patching. This caller supplies
separate stack input and global output buffers. ASCII inputs with each field
at most 31 bytes use Rust; other inputs fall back to the original, including
its unchecked-copy risks. The log reports which path ran. Other callers are
not redirected. Use an isolated game copy. A passing sample comparison is not
proof of equivalence for all inputs or states.

The user reported a successful match and exit with the Rust path logged twice.

### Default console-variable link check replacement

By default the launcher compares a Rust implementation
against the selected engine on 25 test objects, then redirects only the call
at RVA `0x125bf0` if the comparison, engine hash, and expected call bytes all
match. The original helper at RVA `0x125b90` appears to test whether a
console-variable object has both registry links; this role is inferred. The
candidate reproduces the complete 32-bit EAX result, not only the boolean
low byte. A first-call log confirms execution; other calls to the helper are
not redirected.

Set `SHINE_REPLACE_CONSOLE_LINK_CHECK=0` to use the original. The replacement ran during a staged Wine startup, which reached the same
12 curated initialization entries as a comparison run before failing to create
a window in the headless environment. The user subsequently reported that
the enabled replacements worked in an interactive test. A sampled comparison does not prove equivalence across all
states; use an isolated game copy.

### Experimental AVI clock helper

By default the launcher compares the Rust clock-invalidation helper
against the selected DLL on three player objects and, if it passes, redirects
the single call at RVA `0x191e2`, subject to the DLL hash and call-byte guards.
The helper sets the player clock field to `0xffffffff` and returns zero.
Set `SHINE_REPLACE_AVI_CLOCK=0` to use the original; if a check fails, the
original is used. The user reported the enabled replacements worked in an
interactive test.

**The clock helper is not a full AVI player replacement.** Video decoding,
rendering and audio still use original code; the separate null-frame guard
below addresses the observed crash mechanism.

The video clock initializer at RVA `0x195d0` is also enabled by default,
redirecting only the call at `0x191bb`. The launcher finds `Data\Video\intronmg.avi` or
`introhtt.avi` relative to the game root or `Bin` working directory. Alternatively,
set `SHINE_AVI_ORACLE_PATH` to an accessible ASCII Windows path to a test AVI.
The launcher compares both functions against that real VfW stream before
patching. Set `SHINE_REPLACE_AVI_START_CLOCK=0` to use the original. Hash and byte checks still apply; failure leaves the
original call. The test opens this video before the game starts. The user
reported the enabled replacements worked in an interactive test. The clock
initializer preserves the original end-of-stream timing; the separate guard
handles a null frame.

To run the extra clock comparison under Wine:

```sh
python3 scripts/test-render-parser.py --avi ../NMG/HTT/Data/Video/intronmg.avi
```

The same real-file oracle checks Rust AVI file open and close against the DLL:
successful open, reopen, missing file, close, and repeated null close.
Two independently guarded call-site hooks for those functions are on by
default after the same automatic AVI oracle passes. Set `SHINE_REPLACE_AVI_FILE=0`
to keep those call sites original. Other call sites remain original.
This does not change decoder or frame-update behavior.

### AVI null-frame crash guard

The null-frame guard is **on by default** for the selected `ShineEng.dll`.
After `AVIStreamGetFrame`, it ends the movie if the result is null; valid
frames continue in the original engine. This changes failure behavior, not
the video decoder or renderer. A hash and instruction-byte guard rejects
unknown binaries, leaving the original code active. The in-memory x86 bridge
is installed after DLL initialization, without suspending other threads.

On Wine, in a **separate game copy** with the selected baseline DLL and the
intro file restored to `Data/Video/intronmg.avi`, build as above, back up
the original `Bin/Shine.exe`, and copy the new executable there. Launch from
the same working directory normally used for the game:

```sh
SHINE_FIX_AVI_NULL_FRAME=1 SHINE_SKIP_CD_CHECK=1 wine Bin/Shine.exe
```

For comparison with the original crash behavior:

```sh
SHINE_FIX_AVI_NULL_FRAME=0 SHINE_SKIP_CD_CHECK=1 wine Bin/Shine.exe
```

The CD switch is now on by default and bypasses the disc check; use
`SHINE_SKIP_CD_CHECK=0` to restore it. On Windows cmd,
set `SHINE_FIX_AVI_NULL_FRAME` to `1` or `0` with `set`, then launch
`Bin\Shine.exe` from the normal game working directory. To remove the
override, run `set SHINE_FIX_AVI_NULL_FRAME=`. Do not rely on a crash in
the unguarded run: the exact endpoint depends on timing.

Check `shine-rust.log` in the working directory for `AVI null-frame guard
installed` or `AVI null-frame guard disabled`; a rejected guard logs `not
installed`. Each launch appends to this log. The automated `--avi` test
exercises a real VfW decoder returning null through both original update
branches and checks a valid direct frame reaches a mock renderer. It does not
establish all interactive playback, sound, valid-frame stretching, or full game
compatibility. The user reported the guard works during intro playback; exact
test configuration and broader coverage are not established. A null result for
any reason ends playback, possibly early.

Wine may log `fixme:avifile:AVIFileExit (): stub!` at movie cleanup. This is
Wine's own AVIFileExit diagnostic, not a null-frame-guard error. Wine upstream
currently logs this because the API is stubbed; it does not prove complete
library cleanup. Do not remove the engine's call just to hide the message.

#### Run the parser comparison without launching the game

On Linux with Wine, Python 3, and the Windows release build above:

```sh
python3 scripts/test-render-parser.py
```

The script copies `Shine.exe` and DLLs from `../Bin` to a temporary directory,
uses the dedicated Wine prefix `${XDG_CACHE_HOME:-~/.cache}/shine-oracle-wine`, and sets
`SHINE_TEST_RENDER_PARSER=1`. The executable loads the original DLL, runs the
parser comparison and test-only comparisons of the AVI clock helper, the three-global reset at
RVA `0x260f0` and object-field check at RVA `0x125b90`, then exits before
`ShineRun`.
The reset test temporarily changes those globals and restores them; it must
only run in this isolated test process. Its Rust candidate is not hooked.
The object-field candidate is also used by the optional hook described above.
The script requires exit status zero and all three pass log lines. Use `--bin-dir`,
`--prefix`, `--wine`, or `--timeout` to override defaults. The selected engine
hash and entry bytes must still match. This runs original native DLL
initialization and parser code under Wine; it is not a security sandbox.
It does not exercise the hook or a match. Keep occasional full-game tests.

### Experimental first-use debugger trace

`scripts/first-use-gdb.py` provides a GDB Python command that installs
one-shot software breakpoints for entries in a manifest. The initial
`scripts/first-use-init.txt` lists 16 selected, unreplaced engine functions
from the application initialization path, not every function. It records each
first breakpoint hit to a new log and automatically continues.

Connect GDB to a stopped game process **after** `ShineEng.dll` is loaded and
before the code of interest runs. Confirm the selected DLL's hash separately
and determine its actual loaded base (for example from the launcher log);
then in GDB, using absolute paths:

```text
source /path/to/shine-rust/scripts/first-use-gdb.py
shine-first-use 0x10000000 /path/to/shine-rust/scripts/first-use-init.txt /path/to/new-trace.txt
continue
```

Replace the example base with the actual base. The command checks each listed
entry's first bytes but does **not** verify the DLL hash or entire image; it
refuses an existing output file or a mismatched entry. The manifest can be
extended with `RVA HEX_BYTES LABEL` rows after verifying each entry. Functions
called before installation, omitted from the manifest, inlined, or executed in
other DLLs are not covered. Breakpoints can affect timing and debugger
interaction, and multiple threads and Wine's debugger integration have not
been validated. The one-shot mechanism was tested on a local native sample,
and on two original engine functions under Wine, not yet in a game session.
Use a disposable game copy.

To reproduce the automated Wine/GDB test (requires `winedbg`, `gdb`, Python,
the release build and the selected original DLL):

```sh
python3 scripts/test-first-use-wine.py
```

It stages a fresh test directory, verifies the DLL hash, launches the test-only
oracle under a Wine GDB proxy, stops after the DLL loads, then records first
hits on the original parser and global-reset function. It asserts all oracle
comparisons pass and each entry appears exactly once. It uses hardware
breakpoints because software breakpoints modify the code bytes checked by
the oracle. Hardware breakpoint slots are limited and cannot support an
entire-function inventory simultaneously. The test sets
`SHINE_TEST_DEBUG_READY=1` to trigger an intentional debugger breakpoint;
do not set that variable outside the test/debugger. The debugger proxy may
listen on network interfaces: use a trusted isolated environment.

#### Trace a staged game session

On Linux with Wine, GDB, Python 3 and a working graphical display:

```sh
python3 scripts/trace-game-wine.py /path/to/HTT /path/to/new-trace-directory --disable-intros
```

The source directory must contain `Bin` and `Data`; the output directory must
not exist or be inside the source. The script copies the installation to a
temporary directory, replaces its launcher, verifies the selected engine and
OpenGL DLL hashes, disables the CD check, and runs it under Wine/GDB. The
optional `--disable-intros` renames only the staged copies of the intro AVIs.
If the source installation uses different DLLs, `--baseline-dir /path/to/Bin`
can supply the selected DLLs for the staged copy; mixing files from different
installations may affect behavior.
Add `--replace-console-link-check` to test that optional replacement in the
staged session, or `--original-render-parser` to disable the default parser
replacement for that trace.

The curated manifest, trace, debugger transcript, launcher log and engine log
are saved in the new output directory. Review logs for private data before
sharing. Exit code 2 means the engine did not return normally or the session
timed out; a trace can still contain useful partial data. Exit code 0 only
means `ShineRun` returned, not that a match was played. Use `--timeout` to
change the default five-minute limit. The prefix is
`${XDG_CACHE_HOME:-~/.cache}/shine-game-trace-wine`; the game can change it.
This runner uses intrusive software breakpoints, misses DLL-load-time calls,
and observes only the 16 selected entries. It does not force the game to
choose OpenGL; configure the source game to use it. A headless local test
observed 12 entries before window creation failed; full interactive gameplay,
multithread behavior and breakpoint overhead remain unvalidated. The GDB proxy
may listen on network interfaces; use a trusted isolated environment.

An experimental broader manifest is available:

```sh
python3 scripts/trace-game-wine.py /path/to/HTT /path/to/new-trace-directory \
  --disable-intros --manifest scripts/first-use-ghidra-fun.txt --skip-mismatches
```

It contains 3,662 Ghidra `FUN_` candidates from an inventory of 4,852 entries
for the selected DLL. The generator excluded 1,190 named, imported, exception,
or otherwise non-`FUN_` entries; some `FUN_` entries may still be library or
compiler code. The function boundaries are automated inferences. Entry bytes
come from the original PE; relocation or other differences can cause a
mismatch. With `--skip-mismatches`, mismatches and unreadable entries are
recorded in the trace rather than stopping installation; the default is strict.
`scripts/build-function-manifest.py` can rebuild it from complete paginated
Ghidra JSON function-list exports and the matching DLL. A headless test
installed 3,662 breakpoints with none skipped and observed 170 entries before
window creation failed. This is not a complete game trace, and thousands of
software breakpoints can affect timing or correctness, especially with
multiple threads; interactive gameplay remains unvalidated.

The executable initializes callbacks before dynamically loading the DLL, unlike
the original's implicit import (which loads it before WinMain). The binary's
unused `FindWindowA("Shine", NULL)` call is not reproduced. The original icon
is included as `shine.ico` and compiled with MinGW `windres`.
DLL initialization effects, rendering, networking, crash details, callback
counts during a non-returning engine call, and behavior on old Windows versions
have not been verified. This logger does not trace internal DLL calls or catch
native exceptions. Both DLL variants need separate tests.
The current Rust standard library introduces modern Windows runtime imports;
compatibility with the original game's Windows 9x/NT-era systems is not expected.
# Master server hostname

The launcher redirects the loaded baseline DLL's master hostname to
`htt.rys.rs` in memory. It does not modify the DLL on disk. Set
`SHINE_REPLACE_MASTER_HOST=0` to use the original `hiredteam.cm.ru`; if the
baseline hash or expected bytes do not match, the launcher retains the original.
This does not implement a master server or establish service compatibility.
