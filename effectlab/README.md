# EffectLab

Run `./scripts/build-effectlab.sh` from the repository root to build the
gallery in `target/effectlab/`. Use `EffectLab.zip` for installation.
Rebuilding replaces generated files and preserves existing capture directories.

## Original compiler comparisons

Run `python3 effectlab/check_compilers.py` from the repository root with
the installed Gold assets, Pillow and symlink support. It generates three
temporary galleries, packs their labels and checks Rust BSP, portals and
fast VIS with classic lighting against recorded v50 and v51 Wine results.
It also relights each compiled section, changes the first light from
540 to 137, and checks object updates with and without a fresh bake.
These comparisons use `--legacy-bugs --replay-textures` for object
updates so the texture table grows as it does in the original compiler.
The test pins valid Rust fog side indices in place of 13 negative Wine
values. It does not launch Wine.

To keep a section for a separate compiler run, use for example
`python3 effectlab/generate.py target/lab1 --section 1 --compile`.
Sections 1–3 contain Materials through Animation, Water through Liquids,
and Displays through Items respectively. Each section has its own
`labid.stx`, spawn and `shots.json`; use its local camera coordinates.
The default gallery retains its original layout. Both stock compilers
overflow the stack on distant tessellated faces in that layout.

## Liquid damage and death

Run `python3 effectlab/liquid_damage.py` for four original gallery DM matches
and one on the shipped `tmm_dom` map, each checked against native damage.
Add `--replay` to reuse the saved traces or `--tmm` for The Mother-Machine alone.
The pool at `(-600, 560, -600)` combines ordinary water and a `trigger_hurt`
volume. Its 5-point hit costs 2 HP and 2 armor with 100 Arcade armor.
`target/effectlab/tmm-damage/damage.txt` includes both starting armor levels
through death, including combined drowning and trigger hits.
The generated gallery and `damage.csv` live in `target/effectlab/liquid-damage/`.
`liquid-damage-baseline.csv` records the original health changes after
successful comparison. Seconds count from the last dry sample at 50 ms
per tick. Floating-point deadlines can move a hit by a tick depending on
the match clock; the replay checks the exact tick, including lethal overkill.

Each bay runs twice, starting dry at 100 HP with 0 or 100 armor.
The test checks health and remaining armor on every tick. The original player moves
once into the pool, remains there through death and respawns before the
next trial. Native uses the same SLV, original feet positions and initial
clock, calculates immersion and advances its own damage timers. This tests
damage separately from movement, rendering and tactical mode.
The 25 numbered bays use explicit brush contents: lava for the five lava
materials, slime for Green_Slime01 and Acid1, water for the rest including
BloodRed01. Four more bays test shallow and waist-deep lava and slime.
These assignments describe this fixture; other maps can use different
contents with the same materials.

## First-person weapon switches

Run `python3 effectlab/weapon_switch.py` from `shine-rust/`. This builds the
32-bit launcher and runs the verified original DLLs under Wine on Enter.
The local DM player receives all weapons and ammo. Every 80 frames the test
requests the next weapon through `SelectEntityNextWeapon`, cycling from
pistol through Sonic and back. The target is an uninterrupted switch.

Two Rust tests replay `target/effectlab/weapon-switch/switch.txt` (820
samples at a nominal 50 ms step). One compares active weapon, holster,
draw and idle transitions using the interactive switch state machine from
the first visible holster sample. The other checks both action keys,
interpolation (within 0.004 frame), duration (within 10 µs), and that the
shipped native mesh moves. This does not compare pixels, input latency,
interrupted switches or third-person animation.

Run `python3 effectlab/weapon_switch.py --fire` for 54 local DM trials
on Enter. For each incoming weapon the test taps during holster, holds
briefly across the handoff, presses during draw, presses at idle, taps on
the final outgoing update, then holds through spin-up. It gives the player
ammo and extra health to survive splash damage. The original client
predicts one command ahead of the server; the test checks both action
slots and compares native attack eligibility and first-shot timing with
server ammo consumption (pistol: recoil). Captures are under
`target/effectlab/weapon-fire/`. The nominal step is 50 ms. This covers
the first shot with ammo available, not sustained rates or empty weapons.

## Map comparisons

From `shine-rust/`, use the installed `../NMG/HTT/Data` (loose SES and
optimized STX packs). The build backs up a changed `gameplay.json` before
replacing it:

```sh
./scripts/build-effectlab.sh
python3 effectlab/test_generate.py
cargo test --release --test effectlab -- --ignored --nocapture
```

`EffectLab.map` is classic brush source. `EffectLab.slv` is a v51 BSP with
fast VIS and baked LIGHT. Walk east along the clear southern aisle, looking
north. Each sign shows the item, bay ID and defining filename. Look up
`Flags11` in `shots.json`, for example, to find `FlagPinkDirtHole` in
`Effectors/Vicont/Flag.ses` and its `T13/FLAG01VA` texture. Multiple files
mean multiple definitions. Map entities show their class or contents.
Signs require Pillow 10.1+ and `stxtool` at build time. For manual play
extract `EffectLab.zip` beside the staged game's `Data` directory, or copy
`EffectLab.slv` to `Data/Maps/`, `labid.stx` to `Data/Textures/` and
`LabSprays.ses` (when generated) to `Data/Effectors/` in the same staged
game. `compare.py` stages these files and checks their hashes on replay.
From west to east the gallery is arranged in a 6-row hub connected by a
central north–south spine (`X = -88..88`) and matching west and east end
corridors (`Tech_1/T1_128_0`). Each row uses its own wall texture and groups
related rooms (with `swim` moved into `Water` as `Water05`, and `Acid` beside
`Heat` and `Floors` in Row 4). Double-sided hanging ceiling waypoint signs
identify each row and point left/right along the end corridors. The default DM
start spawns in the Row 1 center corridor (`0 64 32`, facing north). The team 1
start is in Gameplay.

The pickup wing in Row 5 has 26 labeled OG entities: Weapons01–09, Ammo01–07
and Items01–10. Non-OG convenience aliases are documented on the signposts of
their canonical items instead of having separate empty bays. The duplicate
`item_health` and `weapon_shotgun` bays were removed from Gameplay.

### Blood, projectiles and player animations

Three dynamic rooms provide 38 visual-comparison bays (`Blood01..05`,
`Projectiles01..10`, `Players01..23`):

```sh
python3 effectlab/suite.py target/dynamic-runs --dynamic
python3 effectlab/summarize.py target/dynamic-runs --sheet target/dynamic.png
```

- **Blood:** air human blood burst (`polyBloodExplode1..5`), robot oil burst
  (`polyOilExplode1..5`), gib air trail (`BloodTrail0`), wall splatter decal
  (`BloodMark0`) and expanding floor pool (`markBloodFlow0`).
- **Projectiles:** in-flight rocket, grenade, blaster and sonic projectiles,
  all four detonations, Elektra `PulserRibbon`, and a static looping
  `SonicProjectile` `client_effect` in `Projectiles10`.
- **Players:** `Baster` idle, run, jump, firing (MachineGun with muzzle flash)
  and death (with blood flow), plus `LR300` robot idle.

`compare.py` enables these scenarios automatically from `shots.json`: OG runs
under the opt-in `SHINE_LAB_SCENARIO=<kind>:<cx>` hook and records timings and
trajectories to `lab-state.txt`, which `ShineNative --render-snapshot` replays
via `--lab-scenario` and `--lab-trace`. When `--lab-trace` is omitted
(`--native-only`), Native drives deterministic built-in timings.

In normal ShineNative play, load `EffectLab` from Custom Maps and walk in
front of a Blood, Projectiles or Players sign. The nearest bay across the
width of the corridor plays its preview on a loop. Moving away stops new
emissions; existing particles and marks can linger. Projectiles10 uses the
map's own looping effect. Preview players appear only during rendering and
do not join the match. The existing full gallery works without rebuilding
the ZIP. Keep `live-bays.txt` in sync with the generated `shots.json` when
changing the layout. Demo playback and snapshot runs bypass live previews.

### Gallery tour

```sh
python3 effectlab/compare.py target/effectlab target/effectlab/captures --gallery
python3 effectlab/check_gallery.py target/effectlab
```

The checker verifies every requested native PNG, checks for motion in 35
selected interior crops and writes `captures/{legacy,modern}/tour.png`.
Motion is a smoke test; the live original comparison uses the spawn view.

| Section | Where to look |
|---|---|
| Materials | Standard effects and 40 T12 cutout slots, with rear views. Missing assets are marked. |
| Flags | Flags01–15, front and rear. Gold backing shows through the holes. |
| Animation | MorphN01–07, OverFlareN01 sequence at Animation08, ScrollN01 at Animation16. |
| Water | Water02 places a mirror under a transparent procedural surface. Pools01 uses HeavyRain01. The water procedure refracts texture samples; a separate scene refraction pass is unverified. |
| Fire | Fire and Heat plus Sparks01–14: HellFire01–13 and HellRising01 cover all 12 spark types in `spark_procedures.ses`, including both lightning types. |
| Lighting | Baked walls, LampFlareN01 corona, red light and style 1 blinking at Lighting03. |
| Mirrors | Mirrors01 portal, translucent Tl panels and Mirrors09–11 reflections. |
| Atmosphere | Fog inside/outside views. Isolate Atmosphere01 and 02 for skyboxes. NightBlueLi has a 5–9 s lightning delay; the gallery samples through 10 s. Flash direction can be outside the camera. |
| Particles | Lines, polygons, snow wave motion, Sprays01 cyan lines hitting the pedestal and emitting orange points, Sprays02 beams and Sprays03 segmented drops. |
| Interactive | Button and repeat trigger linked to the door, lift and respawning breakable. |
| Physics | Ladder, player-only clip, swim volume and jump pad. |
| Gameplay | Health, shotgun, teleporter pair and team spawn. Gold strips mark invisible volumes and arrival points. |

`gameplay.json` lists actions. The native integration test exercises collision,
entity links, pickups, spawn selection, lifts and breakables. See
[gameplay results](gameplay-results.md) for what those checks establish.

Floors has walkable horizontal samples: Enter's `Hell05_purple`
and `LavaRed01`, then `FireCtfBlueN01` and `FireCtfRedN01`. These test
appearance only; the pads have no lava damage. The native gallery looks
down 45 degrees at 1.0 and 1.4 seconds. Live checks use a lower-screen
crop to check color and frame differences; slight camera bob can also
contribute to differences. To run just these cases:

```sh
python3 effectlab/suite.py target/floor-runs Floors01 Floors02 Floors03 Floors04
python3 effectlab/check_visibility.py target/floor-runs --floors
```

Run the dedicated liquid comparisons separately from the default sampler:

```sh
python3 effectlab/suite.py target/liquid-runs --liquids
python3 effectlab/check_visibility.py target/liquid-runs --liquids
python3 effectlab/summarize.py target/liquid-runs --sheet target/liquids.png
```

The 25 cases cover Acid1, BloodRed01, Green_Slime01, LavaGreen01, LavaRed01–04,
Water01Blue01–08, Water02Green01–06, Water03Yellow01, CapsulaWaterGreen01
and PoolN01. The checker compares a strip of pool surface or a foreground
floor crop against the original and rejects flat or unchanged samples.
Camera bob contributes to frame differences; this cannot prove the correct
procedure ran. These are surface tests, excluding bump variants, submerged
fog, damage and particle effects. The Landa `lavan05` definition references
`T50/lava2`, absent from the installed pack (`lava02` is a different name).
WaterN02–09 and LavaN01–02 occur in commented script text.

LiquidFog covers all eight `basic/liquid_fog.ses` definitions. The live
camera looks into a volume with a wall and two markers. The checker requires
the expected color and crop MAE at most 3 on both backends. Gallery views
also include an inside pose. These isolated volumes do not test swimming
through a refracting liquid surface.

```sh
python3 effectlab/suite.py target/fog-runs LiquidFog0{1..8}
python3 effectlab/check_visibility.py target/fog-runs --liquid-fog
```

Submerged pairs blue, green and yellow water with matching fog. Each live
start is inside the pool at Y=146. Separate glove and pistol crops check
the largest mean channel difference against the original (5 and 11 RGB
levels respectively) and unshifted pixel MAE (2 and 8). Live spawn traces
use `--spawn-draw 1` to start the pistol draw at the first pose. In a
Submerged01 capture the original action slot advanced from frame 255
to 284 and 289 at samples 20 and 23. Sparse gallery shots retain idle.
The original changes both projection
scales underwater; replay supplies their ratio after the material clock in
`--shots`. These stationary tests cover tint, fog and weapon composition.
They do not measure entry/exit timing or native generation of the FOV warp.

```sh
python3 effectlab/suite.py target/submerged-runs Submerged0{1..3}
python3 effectlab/check_visibility.py target/submerged-runs --submerged
```

Heat, Liquids and Displays add 25 procedural materials found in shipped maps.
To compare compiled coverage against loose SLVs in the installed Maps directory:

```sh
cargo run --release --example effectlab_coverage -- target/effectlab/EffectLab.slv > target/effectlab/coverage.tsv
```

The audit matches surface texture names and quoted `clefname` references to
indexed scripts with selected directives. All 31 names tagged `procedure`
were present in the expanded fixture. Of 848 matched names, 731 remain
outside it, including 36 tagged `clienteffect`. These include ordinary
material variants. Presence in the BSP does not verify rendering, nested
layers, runtime spawns or procedure support. Check Displays01 and Displays02
especially: MonitorN01 and LightingN11 still differ visibly in live captures.

The generator expands the [standard table](../docs/ShineMap.md#standard-effects)
including the wildcard cutouts and Tesla range. Add cases in `cases()` and
their geometry in `generate()`. The checked-in tests pin selected bay IDs
and coordinates; update them deliberately when changing the layout.
`missing_assets.json` checks effect names, cutout pack entries and sky caps.
Missing specimens retain empty bays. Missing sky caps leave the horizon in
place. This scan does not audit every nested layer. See [directives.json](directives.json)
for separate renderer limitations and open questions.

The Modern gallery sheet labels missing specimens and three deliberately
invisible utility faces (Materials07–09). `T00/PORTAL` is an editor utility;
the visible camera portal is `PortalN01` in Mirrors01. The gold bars behind
the camera are reflection targets. Use `--only Atmosphere02` for a DayBlue
sky test: the native loader selects one sky definition per map. The suite
isolates both skies automatically. Each sky forms the outer wall because
the original rendered a dark wall behind an interior sky panel. The full
gallery shares one sky and cannot verify both materials independently.

```sh
# Keep the layout, remove other exhibits and move the DM start.
python3 effectlab/generate.py target/flare --only Animation08 --compile
# Keep all exhibits, move just the start group.
python3 effectlab/generate.py target/fog --start Atmosphere03 --compile
```

`--only` preserves linked Interactive or Gameplay groups when selecting one
of their members. Mirrors01 keeps its linked stained-glass view (TlN07).
General lighting, labels and spawn infrastructure remain.
Set `EFFECTLAB_DIR` to run the Rust tests against another full default-start
build. The fog test reads `SFog` directly: every side must carry the correct
fog material because a hidden side can supply the volume name.

## Capture

Requires Pillow, Wine, `xvfb-run`, Xauth, GNU timeout and software GL.
Use the selected DLLs in `../Bin` and the launchers built below. Run one
original client at a time: separate Wine prefixes still share host UDP ports.

```sh
cargo build --release --bin Shine --target i686-pc-windows-gnu
cargo build --release --bin ShineNative
python3 effectlab/compare.py target/effectlab target/flags-run --gallery
python3 effectlab/suite.py target/room-runs --gallery
# Run all 299 enabled bays (or the 56 stencil-shadow model bays + Materials44):
python3 effectlab/suite.py target/all-std --all --resume
python3 effectlab/suite.py target/all-enh --models --enhanced-shadows --resume
# Score and sync docs/LAB_RENDERING.md:
python3 effectlab/check_full_frame.py target/all-std --all --crops --stats --sheets-on-diff
python3 effectlab/refresh_counts.py target/all-std docs/LAB_RENDERING.md
python3 effectlab/refresh_counts.py target/all-enh docs/LAB_RENDERING.md --enhanced
python3 effectlab/refresh_counts.py --verify-shots target/effectlab/shots.json docs/LAB_RENDERING.md
# Replay the same SLVs, traces and original frames after a renderer change:
python3 effectlab/suite.py target/replayed --reference target/room-runs
python3 effectlab/summarize.py target/room-runs --sheet target/rooms.png --gallery target/gallery.png > target/room-runs.csv
python3 effectlab/check_visibility.py target/room-runs
```

To retest a native change with the same original frames, reuse the compiled
bay and its saved trace. The runner checks the SLV hash, capture settings
and measured frame metadata before comparing both backends.

For iterative checks, rebuild `ShineNative` and use `suite.py --reference`
with a fresh output directory. The suite stages game data once per reference
run, replaces the map and generated assets for each bay, and starts a new
renderer process for each backend. Fresh Wine captures still use independent
stages. Native replays render all 24 live frames but read back and encode
only frames 20 and 23. Gallery captures still save every requested view.
For manual `--render-snapshot` runs, repeat `--save-shot live20 --save-shot live23`
to select outputs from `--shots`; omit the filter to save them all.

```sh
python3 effectlab/compare.py target/room-runs/Atmosphere05 target/fog-replay \
  --reference target/room-runs/Atmosphere05/captures
```

`compare.py` reuses the demo comparison staging code and a private copy of
the game. `SHINE_CAPTURE_LIVE=1` with `SHINE_CAPTURE_DEMO_FRAMES` allows
readback during connected play. The default timedemo guard remains in effect
without that opt-in. The original DLLs run via the replacement launcher.
Readback captures frames 20 and 23 with no movement or activation. Both
ShineNative backends load the same staged SLV and replay all 24 camera poses
in order, using the measured XYZ, yaw, pitch, scene time and vertical FOV.
Live traces append two floats to the 17-column demo format: renderer scene
time and the wall texture-coordinate clock. The latter advances independently
of client time and can start thousands of seconds ahead. `--shots` accepts it
after vertical FOV. Archived 17-column traces fall back to client time for
both clocks. A new live capture is required to verify the Fire01 scroll phase.
Live shots use `--replay-frames 1` to advance procedures once per captured
frame without synthetic warmup. Sparse gallery views keep the 25 Hz warmup.
This matters because particle sprays advance once per rendered frame.
Only the two matching frames are retained. The runner rejects roll and
nonstandard aspect ratios. `report.json` records the SLV digest, graphics, commands,
camera metadata and full-frame RGB errors. Each backend gets PNGs and
absolute differences. HUD, console messages, weapons and timing can affect
these measurements; there is no pass threshold.

`--gallery` additionally samples enabled bays in a separate process at 1.00 and 1.15 seconds,
plus rear, fog interior and elevated water views. `--native-only` skips Wine
and runs that gallery alone. The extra views have no original reference.
For the separate sky occlusion regression, run these in a fresh directory.
The interior sky panels must leave the solid rear wall visible in all three renderers.

```sh
python3 effectlab/suite.py target/sky-panels --sky-panels
python3 effectlab/check_visibility.py target/sky-panels --sky-panels
```

`suite.py` runs one original comparison per room plus additional portal, sky and fog cases, or accepts bay
IDs after its output directory. The suite's `--gallery` adds the extra
native shots to Flags11 only. Each bay gets its own compile with a moved
start; compare hashes within each run. Logs and captures stay under the bay ID.
`summarize.py` checks the completed reports against their SLVs, expected
spawn coordinates, projection and replay clocks. Each CSV row gives the
measured pose, client timestamp, per-channel mean absolute error in 8-bit
RGB levels and both renderer clocks when available. Check the
suite exit status too: a run that failed before writing a report has no rows.

For Flags11 the CSV also counts gold-colored pixels in the flag interior
(`x=205..434`, `y=85..269` at 640×480). The threshold in `gold_pixels`
is a proxy for visibility of the backing through holes. Use the actual PNGs
when adjusting the lighting, pose or materials. The count alone cannot
identify which renderer stage caused a difference.

The visibility check rejects empty flag cutouts, fog, snow, mirrors and
remote portal views using deliberately low pixel-count thresholds. It
checks the original as well as both native backends. These checks are
specific to this map and framing. They cannot establish pixel parity.
Fire01 checks visible red pixels and a mean RGB error of at most 1 inside
the flame, since a phase shift can preserve the overall color distribution.
Atmosphere01 and Atmosphere02 require blue and brown mountain silhouettes,
respectively, and mean RGB error at most 5 in a fixed horizon crop.
Atmosphere05 also requires full-frame mean absolute error at most 8 on
each backend: the old opacity gradient passed the bright-pixel check
with error above 33, while the texture pass measured 2.59–3.09.

[Recorded baseline](baseline.csv): two frames per start position,
using the medium preset and Mesa software GL. Before the cutout fix,
the original showed 3,710 and 3,723 gold pixels in Flags11 and both native
backends showed zero. The original
captures also contain console warnings, including a server connection timeout,
and the original log warns about a missing lightmap on `t05/flor03g0`.
Treat the full-frame errors as diagnostics, not acceptance thresholds.

`gameplay.json` is a fresh manual recording sheet; null means no manual run.
See [native gameplay results](gameplay-results.md) for automated measurements.
The opt-in Rust tests exercise the default compiled fixture;
their probes use world coordinates and do not send player inputs to Wine.
