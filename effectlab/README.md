# EffectLab

From `shine-rust/`, use the installed `../NMG/HTT/Data` (loose SES and
optimized STX packs) and a fresh output directory:

```sh
cargo build --release --bin ShineMap
python3 effectlab/test_generate.py
python3 effectlab/generate.py target/effectlab --compile
cargo test --release --test effectlab -- --ignored --nocapture
```

`EffectLab.map` is classic brush source. `EffectLab.slv` is a v51 BSP with
fast VIS and baked LIGHT. Walk east along the clear southern aisle, looking
north. Digit panels count from 01 in each room. `shots.json` and source
comments give the names. The room order is Materials, Flags, Animation,
Water, Fire, Lighting, Mirrors, Atmosphere, Particles, Interactive, Physics
and Gameplay. The DM start faces Flags11, `FlagPinkDirtHole`, backed with
gold. The team 1 start is in Gameplay.

The generator expands the [standard table](../docs/ShineMap.md#standard-effects)
including the wildcard cutouts and Tesla range. Add cases in `cases()` and
their geometry in `generate()`. The checked-in tests pin selected bay IDs
and coordinates; update them deliberately when changing the layout.
`missing_assets.json` checks effect names, cutout pack entries and sky caps.
Missing specimens retain empty bays. Missing sky caps leave the horizon in
place. This scan does not audit every nested layer. See [directives.json](directives.json)
for separate renderer limitations and open questions.

```sh
# Keep the layout, remove other exhibits and move the DM start.
python3 effectlab/generate.py target/flare --only Animation08 --compile
# Keep all exhibits, move just the start group.
python3 effectlab/generate.py target/fog --start Atmosphere03 --compile
```

`--only` preserves linked Interactive or Gameplay groups when selecting one
of their members. General lighting, labels and spawn infrastructure remain.

## Capture

Requires Pillow, Wine, `xvfb-run`, Xauth, GNU timeout and software GL.
Use the selected DLLs in `../Bin` and the launchers built below. Run one
original client at a time: separate Wine prefixes still share host UDP ports.

```sh
cargo build --release --bin Shine --target i686-pc-windows-gnu
cargo build --release --bin ShineNative
python3 effectlab/compare.py target/effectlab target/flags-run --gallery
python3 effectlab/suite.py target/room-runs --gallery
python3 effectlab/summarize.py target/room-runs --sheet target/rooms.png > target/room-runs.csv
```

`compare.py` reuses the demo comparison staging code and a private copy of
the game. `SHINE_CAPTURE_LIVE=1` with `SHINE_CAPTURE_DEMO_FRAMES` allows
readback during connected play. The default timedemo guard remains in effect
without that opt-in. The original DLLs run via the replacement launcher.
Readback captures frames 20 and 23 with no movement or activation. Both
ShineNative backends load the same staged SLV and use the measured XYZ,
yaw, pitch and client time. Native snapshots assume the default projection
and zero roll. `report.json` records the SLV digest, graphics, commands,
camera metadata and full-frame RGB errors. Each backend gets PNGs and
absolute differences. HUD, console messages, weapons and timing can affect
these measurements; there is no pass threshold.

`--gallery` additionally samples enabled bays at 1.00 and 1.15 seconds,
plus rear, fog interior and elevated water views. `--native-only` skips Wine
and runs that gallery alone. The extra views have no original reference.
`suite.py` runs one original comparison per room by default, or accepts bay
IDs after its output directory. The suite's `--gallery` adds the extra
native shots to Flags11 only. Each bay gets its own compile with a moved
start; compare hashes within each run. Logs and captures stay under the bay ID.
`summarize.py` checks the completed reports against their SLVs, expected
spawn coordinates and projection. Each CSV row gives the measured pose,
timestamp and per-channel mean absolute error in 8-bit RGB levels. Check the
suite exit status too: a run that failed before writing a report has no rows.

For Flags11 the CSV also counts gold-colored pixels in the flag interior
(`x=205..434`, `y=85..269` at 640×480). The threshold in `gold_pixels`
is a proxy for visibility of the backing through holes. Use the actual PNGs
when adjusting the lighting, pose or materials. The count alone cannot
identify which renderer stage caused a difference.

[Recorded baseline](baseline.csv): 12 start positions, two frames each,
using the medium preset and Mesa software GL. The original shows 3,710
and 3,723 gold pixels in Flags11; both native backends show zero. Original
captures also contain console warnings, including a server connection timeout,
and the original log warns about a missing lightmap on `t05/flor03g0`.
Treat the full-frame errors as diagnostics, not acceptance thresholds.

`gameplay.json` is a fresh manual recording sheet; null means no manual run.
See [native gameplay results](gameplay-results.md) for automated measurements.
The opt-in Rust tests exercise the default compiled fixture;
their probes use world coordinates and do not send player inputs to Wine.
