# ShineMap Rust implementation checklist

**Status — 2026-12-28.** ShineMap builds playable v50
and v51 SLVs from stock TrenchBroom exports. All ten profiles ran in Linux
TrenchBroom. All 31 shipped SLVs round-tripped through the other format
byte for byte, and all 31 reconstructed levels built and loaded. Conversion,
recompilation from recovered MAPs and matching a fresh original compiler
run are three different tests. Arbitrary-source parity is still open.

## Remaining work for complete parity

Track editor configuration, FGD coverage, licensing and submission in the
[TrenchBroom upstream checklist](TrenchBroom-upstream.md).

Use the matching [original compiler](ShineMap-compiler.md) with **one
worker**, the same MAP, assets, INI and switches. Compare decoded entries
before comparing archive bytes. For a mismatch, save the smallest reproducer,
record the first differing field and add a regression. Keep portable defaults
and `--legacy-bugs` results separate. The numbered sections below record
completed checks and historical measurements.

### Finish the large-map comparisons

- [ ] **v50 `konst`: verify exact VIS against Wine.** Compare all 15
  decoded entries and 1,339 PVS/PHS pairs against serial Wine on the
  same 501,528-byte PRT1. The first serial Wine run timed out at 24 hours
  (status 124). The restored archive still matched the 14-entry input
  byte for byte. The Xvfb retry exited 1 before its 72-hour limit,
  leaving the same unchanged input. Its log ended at the portal count;
  the cause is unknown. A headless Wine control in a dedicated prefix
  matched all 15 **fast** entries and 1,339 PVS/PHS pairs. The headless
  serial exact run exited 1 after 48,248.90 s with empty stderr and the
  unchanged 449,108-byte BSP. A traced `+vis -threads 1 -v` control on
  a 13-portal room matched all 15 decoded entries and all 26 `cansee`
  counts against Rust checkpoint bit counts by directed portal ID.
  On `konst`, the first 1,083 verbose counts matched out of 11,470
  directed portals. Counts alone cannot verify which bits were set.
  Require `SVisibility` before comparing complete PVS/PHS rows.
  The original engine matched both grazing
  rays; see [Compiler fixtures](#compiler-fixtures).
- [x] Reconstruct the ordinary v50 `konst` VIS inputs from the shipped
  level after loss of the verification cache. `--decompile-map` without
  `--preserve-axes` produced 514 brushes and 91 patches (`7f948cdf0fa23c72`
  with the `Hired Team: Trial Gold` editor header).
  Fresh serial Wine and Rust BSPs matched all 14 entries (`cfde02c94df034d1`)
  and the surviving raw PRT1 (SHA-256
  `5e97e0235d2d772093f3566b5a8cb51ac1ad0ae74befa0267ffb7e5a141d2579`).
  The original exact job's open log confirmed 1,339 clusters and 5,735
  portals; its deleted staging directory contained no recoverable result.
  The separate standalone **fast** control matched all 15 decoded entries
  (`610bfd061d38b6bc`), 1,339 PVS/PHS pairs and every archive byte after
  masking unused padding. See `recovered_konst_serial_vis_inputs_and_fast_control`.
- [x] Compare ordinary `konst` exact VIS across Rust worker counts.
  Independent cold runs matched all 11,470 checkpoint records by ID,
  including checksums. Both and a one-worker resume produced identical
  560,814-byte archives (`1260ea977176ac0f` decoded). All 1,339 PHS
  rows matched the union of visible clusters' PVS rows. The packaged
  `e569fc7d` Linux binary also resumed each checkpoint with two workers
  without changing it and reproduced every archive byte. Cold and
  resumed measurements under concurrent load:

  | Run | Wall (s) | User CPU (s) | Peak RSS (KiB) |
  |---|---:|---:|---:|
  | Cold, four workers | 7,418.33 | 12,719.41 | 181,992 |
  | Cold, one worker | 23,636.98 | 14,047.39 | 75,268 |
  | Resume four-worker checkpoint, one worker | 0.126 | 0.091 | 24,576 |
  | Cold, eight workers, reconstructed stage | 4,243.30 | 9,320.51 | 328,024 |

  The reconstructed stage used the fresh Rust BSP. Its exact build matched
  the earlier decoded hash and all 1,339 PHS unions (1,314,024 visible and
  1,792,879 audible bits). The current one-worker resume reused 11,470/11,470
  rows, preserved the checkpoint and reproduced the cold archive byte for
  byte. Its SHA-256 (`c4853dd9a93fb47b9d66cb6e75b3f009457a9382106114382208feaa2fe88083`)
  differs from the earlier stage's raw hash. The old files are unavailable
  for a byte comparison. Serial Wine exact VIS remains a separate check.

- [x] Validate padding using only the final word of each checkpoint
  row. In 12 interleaved runs per binary per checkpoint pinned to one
  CPU, median user time for a complete one-worker resume fell from
  68.15 to 55.77 ms on the serial checkpoint and from 66.10 to 52.20 ms
  on the four-worker checkpoint versus packaged `e569fc7d`. All 48
  archives matched the cold output byte for byte. Setting either unused
  bit in the last record with a recomputed checksum failed with code 1,
  kept the checkpoint unchanged and wrote no SLV. This speeds up reuse;
  cold exact flow still needs separate measurement.

- [x] Compare exact VIS on the preserved-axis `konst` export with
  the ordinary export. Four-worker Rust took 12,784.03 s wall,
  14,331.95 s user and 170.29 s system, peak RSS 194,668 KiB under
  concurrent load. All 14 BSP entries matched the preserved-axis
  base. After normalizing line endings, only two portal lines changed:
  the Y coordinates at X=1584, Z=396 on 192→197 and 192→195 became
  −59.135796 instead of −59.135803 and −59.135799 respectively.
  All 11,470 directed records including checksums matched by ID.
  Independently rebuilding 1,339 PVS/PHS pairs from those records
  reproduced every bit (1,314,024 visible and 1,792,879 audible).
  `SVisibility` matched the ordinary export byte for byte. The complete
  preserved-axis build had decoded hash `05f6e1ef0d1c6294`. Reusing
  its own checkpoint on Linux (one worker, 0.52 s) and Windows GNU
  under Wine (two workers) reproduced all 559,985 archive bytes.
  Different portal text still requires separate checkpoints.
- [x] Isolate the 4,892 differing `konst` spawn-view pixels. Of 4,889
  stable differences, replacing only the shipped lightmap reproduced
  the rebuilt RGB at 4,800. Forcing all clusters visible changed none
  of these 4,889 pixels on either level.
- [x] Before the patch shadow fix, portable `konst` normal sampling with
  `-point 0.75 -stylesmin 5 -x87` on the shipped BSP matched the
  entire crop and 17 of 19 entries. The remaining differences were
  18 grid and 117 lightmap bytes.
  After the patch plane and grid corrections, a full portable bake
  (`167b8abb46be3e31`) differed in 11 grid and 25 lightmap bytes,
  each by at most two. Adding `-legacyfans` resolved all 36.
- [x] Use v50 BSP patch links for classic shadow casting. On `konst`,
  selecting facets through `SLeafFaces` fixed all 92 previously differing
  lightmap bytes and five of seven grid bytes in a reduced bake. Five
  narrow-divider fixtures per format matched all 320 decoded entries
  across combined builds and standalone relights. ShineNative loaded
  all 20 original and Rust relights and all 40 byte-identical Linux
  and Windows GNU combined builds and relights. Storing the patch plane
  and truncating live ambient red fixed the last two grid bytes in
  the reduced bake. All 1,452 direction and RGB records (34,848 bytes)
  matched Wine at grid points 4805, 49850, 97044 and 108203.
- [x] Recheck the full legacy `konst` bake after correcting patch plane
  storage and ambient red truncation. Serial v50 Wine `+light -point 0.75`
  finished in 2,202.04 s. Rust `--legacy-bugs` with `-x87` matched all
  19 decoded entries (`55c3b605373f4156`). Both matched the shipped
  grid and lightmaps. Only `SLStyles`, `SLStyleData` and `SSurfaces`
  differed from shipped. ShineNative loaded all three levels.
  `original_konst_normal_sampling_with_uncropped_styles` passed in
  5,943.50 s with four workers under concurrent load.
- [x] Check default LIGHT on the shipped BSP (`10eb5701089af9d9`) and
  both recovered exports: serial Wine hashes
  `0dab9140a64ee955` (default, exact VIS) and `ccc6a67493bdff4d`
  (preserved axes, fast VIS). Each differed from the earlier Rust build
  by 94 lightmap bytes and five grid bytes.
  Fresh decodes matched all 57 serial Wine entries across the three
  pairs. Rust ran standalone on the shipped and ordinary recovered
  BSPs and combined on the preserved-axis MAP. Every pair matched
  1,130,496 lightmap bytes, 2,954,952 grid bytes and 2,211 style
  rectangles. ShineNative loaded all six levels. The ordinary relight
  retained the 455,242-byte input `SVisibility` (`5b7ec297864bd036`);
  the independent original VIS comparison is tracked separately.
- [x] Compare `konst +light -threads 1 -point 0.75 -extrawide` with
  the corrected Rust `-x87` bake. The first serial Wine trial timed
  out at 5,400 s without writing. The fresh retry finished in 4,874.71 s
  (`45031efc19d988d7`). ShineNative loaded both levels. Of 19 entries,
  15 matched outright. All 207 differing `SLighting` bytes were in
  columns 126–127 of full-width receivers. Expanding the style tables
  by surface, style and coordinate found 10,074 extra nonblack Wine
  pixels, all in those columns on surfaces 3138–3142. Only rectangle
  counts and offsets differed in `SSurfaces`. Masking the two columns
  on the twelve full-width receivers (3060–3065 and 3138–3143, 2,112
  texels total) gave identical lighting and switched pixels. See
  `original_konst_wide_interior_and_switched_pixels`.
  The packaged `e569fc7d` Linux build took 2,154.63 s with four
  workers. ShineNative loaded the result (`b61df1d8bf4549cc` decoded;
  `6830575be8c2c5f0` with the edge mask and 52,244 expanded nonblack
  switched pixels). Against the earlier wide bake, seven grid bytes
  and 221 lightmap bytes on 14 surfaces changed, none in the masked
  columns. The grid now matches shipped. Wide sampling still differs
  from shipped in 239,901 lightmap bytes.
  At the 40-second original-client spawn view, serial Wine and both
  Rust wide bakes agreed on all 207,387 stable pixels across twelve
  grabs each. All three differed
  from shipped on 3,022 pixels (summed RGB error 19,438, maximum 26).
- [x] Verify `-legacyfans` with portable v50 `-point 0.75 -stylesmin 5
  -x87` on the shipped `konst` BSP. All 19 decoded entries and the
  complete 2,314,615-byte archive matched (SHA-256
  `a0d709b0ec3b87af6cce3f4dff4550c7027a34a1f0c5ae54f12f5ed0436ff467`).
  Windows GNU under Wine with three workers and Linux with four
  reproduced the same SHA-256 as the installed archive.
  ShineNative loaded both files. The original client reached 40 seconds
  and matched all 207,400 final crop pixels, including 207,387 stable
  across twelve captures per level. This uses the installed geometry.
  The serial release test run passed both the whole-archive assertion
  and `portable_konst_normal_sampling_recovers_shipped_styles` in
  2,117.61 s under concurrent load.
- [x] Recheck the fitted `konst` spawn view on recovered geometry.
  The [recovery commands](ShineMap-compiler.md#approximating-installed-bakes)
  reduced the shipped/rebuilt difference from 4,889 to 22 stable
  pixels, including ten on the overlapping triangle fans.
  Rebaking that reconstruction with `-legacyfans` changed 153 lightmap
  and 23 grid bytes. Both loaded in ShineNative. In the original client
  the two reconstructions agreed on all 207,387 stable pixels across
  twelve grabs each. Against shipped, both had summed absolute RGB
  error 1,644 and maximum channel error 73. The byte-exact fitted
  result above applies only to the shipped BSP.
- [x] Preserve diagonal texture axes on request during MAP recovery.
  At `8e5ceb5f`, `--decompile-map --preserve-axes` adjusted 858 faces
  across 28 of 31 shipped levels. All 31 exports built in both formats,
  using recovered static models for `Cross` and `PONR`. On `konst`,
  both original compilers matched all 28 decoded BSP entries and both
  raw portal files. The adjusted fast-VIS build reduced same-settings
  crop differences from 90 to 23 (58 to 11 with flat lightmaps).
- [x] Compare the 62 adjusted builds with serial Wine. All 62 raw
  portal files and 892/906 decoded entries matched. The remaining
  14 entries contain unused fields or an invalid Wine fog side.
  `recovered_diagonal_axes_both_compilers` and the default v50 recovery
  regression passed together in release mode, including all 120
  unchanged full-source object updates.
- [x] Extend `--preserve-axes` to keep diagonal lightmap projections.
  On matched faces, lightmap dimension mismatches versus shipped
  fell from 179 to 20 in v50 and 195 to 39 in v51. The default MAP
  export is unchanged. Rebuild portals after changing recovery settings.
  The expanded option adjusted 1,757 faces on 29 levels. Linux and
  Windows GNU/Wine agreed byte for byte on all 31 MAP exports and
  both `konst` BSP archives. Serial Wine matched 62/62
  portal files and 891/906 decoded BSP entries. Both release recovery
  regressions passed, including all 120 unchanged object updates.
- [x] Recheck `konst` fast VIS and the default LIGHT spawn view with
  both axis corrections. Serial Wine matched all 15 BSP/VIS entries.
  The adjusted crop differs at 21 stable pixels from the shipped BSP
  relit at the same settings, down from 90 before either correction.
- [x] Profile the next 150 serial `konst` rows after 3,501 completions.
  The instrumented checkpoint matched the original serial prefix and
  all 3,651 rows matched the four-worker checkpoint by ID. Of 500,171,688
  candidate planes, 162,655,385 involved two quads and 181,273,652
  survived the separator tests. There were 412,506,808 clip calls
  (294,322,772 on quads), 191,304,898 edge intersections and 2,388,747
  completed-window hits in 18,655,346 attempted lookups including warmup.
- [ ] **Optimize expensive exact rows.** Compare identical rows from the
  3,501-row checkpoint, then repeat cold on `konst`, `customs` and
  `ruscus58`. Require repeatable gains, bounded memory and unchanged exact
  output with one and multiple workers. Keep fast VIS opt-in.
- [x] **Verify default-spacing `PONR` radiosity.** Combined serial Wine
  returned 0 after 23,230.04 s. `xvfb-run` then returned 1 during display
  cleanup. Fresh decodes of combined and standalone Wine and both
  post-sphere-fix Rust builds matched all 17 entries (`798c3c387db040ed`)
  at two bounces: 83 × 110 × 14 grid, no switched styles, 24,276 vertices
  and 51 pages. All 1,760,929 archive bytes matched after clearing only
  SPCK bytes 8–11 and padding after entry name terminators. ShineNative
  loaded all four archives. Combined Rust took 4,651.58 s and standalone
  4,665.48 s under concurrent load. The six coarse exact-VIS builds used
  `[LIGHT] LMResolution=64` before BSP.
- [x] Recheck default `halls` after the portal sphere fix. Combined
  serial Wine finished in 6,174.62 s. Combined and standalone Wine and
  both Rust paths matched all 20 decoded entries (`b138067b3c66fe88`):
  48 × 55 × 10 grid, 117 rectangles, 7,938 style bytes, 18,961 vertices
  and 25 pages (1,228,800 bytes). ShineNative loaded all four. All
  1,159,594 archive bytes agree after masking SPCK bytes 8–11 and
  padding after entry name terminators. The Rust pair differed in four
  header and 566 name-padding bytes; Wine differed in 20 padding bytes.
- [x] Isolate the default `ruscus58` discrepancy on surface 1745
  (`t28/floor1`), page 4, x=26–36, y=0. At `f13b349d` both Rust paths
  wrote red 254 instead of 255. Restoring the portal sphere test from
  `004659b0` and `00461970` matched all 368,578 world samples in the
  standalone Wine captures: coverage, direct RGB, first and second
  bounce RGB and post-seam RGB. All 17 decoded entries matched
  (`e66c7d6213aaa96d`), including 1,474,560 lightmap bytes.
  At `5a360c03` the combined and standalone Linux outputs and the
  packaged Windows GNU standalone relight were byte-identical (SHA-256
  `9ea72ca268e6b5940da212d9f9f3d737eff16809f3effdf5b20ce0ada19af017`).
  Both original Wine paths produced the same decoded entries. ShineNative
  loaded all five archives.
- [x] Compare coarse `PONR` with two bounces. Combined BSP/VIS/LIGHT
  and standalone LIGHT matched all 17 entries each against serial Wine
  (`92fca18415e0032f`). Both paths produced 344,064 lightmap bytes,
  an 83 × 110 × 14 grid, 24,276 vertices and no switched light records.
- [x] Compare coarse `halls` with two bounces. Both paths matched all
  20 entries each against serial Wine (`852ef13d79d644f3`), including
  196,608 lightmap bytes. Changing spacing raised the switched rectangle
  count from 117 to 160 while reducing `SLStyleData` from 7,938 to 3,183
  bytes. Both `halls` and `PONR` retained identical light grids and
  vertex RGB across spacings. ShineNative loaded all eight coarse
  archives from the two maps, including the original compiler outputs.
- [x] Compare coarse `ruscus58` with two bounces. Combined and standalone
  matched all 17 entries each against serial Wine (`a2397404cf206b71`).
  Only `SLighting` changed from one bounce, by 18,029 of 393,216 bytes.
  The first red change was 155 to 156 at page 0, (59, 0). ShineNative
  loaded both Rust and both original Wine archives.
  After the portal fix, the six coarse builds across all three maps
  still matched all 108 decoded Wine entries and loaded in ShineNative.
  All 52 targeted release tests passed, including the default `ruscus58`
  combined float capture and standalone decoded archive regression.
- [x] Check the three coarse layouts before LIGHT. All 43 decoded BSP
  entries matched serial Wine. The `coarse_bsp` tests pin `halls` (25
  pages reduced to 4), `PONR` (51 to 7) and `ruscus58` (30 to 8).
  For `halls` and `PONR` the original exact visibility stayed identical;
  only `SSurfaces` bytes 44–99 and vertex lightmap UVs changed.

### Close compiler discrepancies

- [x] Match reconstructed `Summoning` fast VIS and classic LIGHT on
  v50 and v51. A collinear leading triangle changed 345 PVS and 23 PHS
  bits in v50. Using emitted plane normals in combined LIGHT fixed
  both grids, lightmaps and switched tables. The only remaining decoded
  differences are unused UVs and v50 effect texture fields.
- [x] Isolate the collinear opening in a three-cluster corridor. All 16
  standalone `SVisibility` entries matched single-worker Wine, including
  exact, fast and unsorted flow in both formats and both v51 direct modes.

- [x] **Large area emitters:** match serial v51 Wine on 120 fractional
  and off-axis cases at zero bounces, 11 one-bounce repeats and five
  stronger sources at both settings. Six zero-bounce cases exposed
  [two ordering errors](ShineMap-compiler.md#volume-emitter-order).
  Combined and standalone LIGHT matched all 4,512 decoded entries;
  ShineNative loaded all 282 archives. Windows GNU under Wine with four
  workers reproduced all 131 initial Linux serial combined archives.
- [x] **SES and materials:** with light and flare styles enabled, both
  moving-platform pairs matched all 20 gameplay crops from the original
  client at 0.0625 s steps. Match all 201 camera, snapshot and scene-time
  records first. The v50 pair also matched material time. Camera Z settled
  at 77.0125, rose to 83.04181 at frame 50 and returned to 95.0125 by
  frame 70. Disconnecting the trigger changed 207,388 of 207,400 pixels
  at frame 200 in each format, after the camera returned.
- [x] Check the disconnected trigger and alternate light target at
  matching scene times in both formats. All 80 gameplay crops matched;
  full-frame differences stayed within the top 49 rows. Earlier wall-clock grabs gave
  3–8 shared exact crops per compiler pair, with no shared crops across
  the three different targets.
- [x] Compare stacked per-pixel `Alpha` and `ColorAlpha` panes in game.
  Eight switched and four static builds matched all 208 decoded Wine
  entries. ShineNative loaded all 24 levels. The original switched
  view matched in all eight pairs but did not distinguish pane order.
  Turning the camera to 90 degrees with a weaker local light and a
  static light beyond both panes made order affect 9,567 v50 and 9,569
  v51 pixels in the most frequent crop of twelve. Both v50 pairs
  matched; both v51 pairs differed at (616,204) and (612,299) by one
  unit per affected channel. The sign reversed between the two runs.
  With live OpenGL readback at 0.0625 s steps, pair runs by all 201
  camera, snapshot and scene-time records before comparing pixels.
  The independent material clock still differed. All 80 gameplay crops
  (20 frames per pair) matched exactly. Only 13 complete 800×600
  frames matched; all differences were confined to the top 49 rows
  with interface and FPS display enabled.
- [x] Compare duplicate SES paths across Wine ANSI code pages 1251,
  1252, 1250 and 932. With 16 pairs per code page and compiler, all
  52 builds with both names encodable matched Rust. Of 24 with only
  one encodable name, 14 matched and ten differed only in `STexInfo`.
  The remaining 52 had neither name encodable: Wine missed both
  definitions, changing texture records, brush sides, surfaces and
  vertices. Windows GNU/Wine and Linux Rust produced byte-identical
  BSPs in all 128 trials. Keep readable Unicode paths even under `--legacy-bugs`.
  See [compiler notes](ShineMap-compiler.md) for reproduction details.
- [x] Match v50 extension handling on linked STX frames. For
  `other/Vil2.1.tga`, Rust previously ended the chain early, emitting
  12 texture records instead of 16. Strip a suffix separately for the
  published name and archive lookup. Across 28 v50 and 12 v51 builds,
  all 640 decoded BSP/LIGHT entries matched serial Wine. All 40 unchanged
  object updates reproduced their input archives, and Windows GNU/Wine
  matched Linux byte for byte. ShineNative loaded all 120 Rust outputs.
  `original_linked_textures` pins both versions and the two-step lookup.
- [x] Run a linked-texture `arc02` Deathmatch room in the original game.
  Link `a_city_1/Vil1` to `other/Vil2.tga`, then `other/SR1` and back
  to the source. Both exact VIS/classic LIGHT builds matched all 34
  serial Wine entries. All four clients reached 40 seconds and each
  Rust final crop matched its original compiler counterpart at every
  pixel. Removing the link only at v50 compile time changed 1,908 of
  207,400 crop pixels with the same runtime assets. Only `STexInfo`,
  `SSurfaces` and `SBrushSides` changed. ShineNative loaded all five
  levels. This checks the final view, not animation timing.
- [x] Stack two static filter brushes in both orders with `Alpha` and
  `Color` or `ColorAlpha`. Vary `LFPerPixel` and add a switched light
  opposite the steady light. Both classic compilers and v51 volume LIGHT
  with zero and one bounce matched serial Wine on all 64 combined builds
  and 64 relights (2,112 decoded entries). ShineNative loaded all 256
  archives. `switched_light_through_stacked_filters` pins four switched
  cases across all four lighting modes. In-game switching remains open.
- [x] Match `SurfLStyle` and `RgbStyle 'LightStyle'` assignment order
  for flare records. All 48 directive probes, 64 combined door builds
  and 32 classic relights matched serial Wine (2,592 decoded entries).
- [x] Reproduce v51 volume relighting of a previously lit door under
  `--legacy-bugs`. All 32 volume relights and 18 additional passes
  switching between classic, volume, `-tracelight` and different
  `-stylesmin` thresholds matched serial Wine (900 decoded entries).
  ShineNative loaded all 194 corrected Rust outputs across the flare,
  door and repeat probes. Portable relights replace the tables. Legacy
  relights validate retained rectangles and count them toward atlas limits.
  At `432ac845`, the packaged Windows GNU executable under Wine with
  four workers reproduced all 194 serial Linux archives byte for byte.
- [x] Rebind previously lit flares after SES changes. Both formats clear
  automatic styles on `NoBreakable`; v51 also does so on `NoLStyle`.
  Test `-noflarelights` separately on new and previously lit v51 levels.
  All 12 SES edits and 48 disabled-light cases matched serial Wine (998
  decoded entries); ShineNative loaded all 60 Rust archives.
- [x] Trigger a moving `func_door` platform with two style 32 lights,
  a separate style 33 light and two flares. The ceiling flare retained
  explicit/automatic styles 32/0 and the platform 7/128. Both versions
  matched serial Wine with and without `trigger_once` (72 entries,
  24 versus 21 switched rectangles). All 440 original dedicated-server
  bot records matched byte for byte. Baster reached Z=22 and returned
  to 40; without the trigger he stayed at 40 after landing. All four
  original-client final crop pairs matched at 40 seconds. The triggered
  and stationary views were identical then, so this does not demonstrate
  a visible light transition. ShineNative loaded all eight levels.
- [x] Reproduce extra `STexInfo` records from full-source `-onlyobjs`
  with `--legacy-bugs --replay-textures`. Both originals appended copies
  of records 3, 7 and 8 on each platform update. Three unchanged passes
  and two trigger target edits per format matched all 180 decoded
  entries. Windows GNU/Wine reproduced all ten Linux archives byte
  for byte. Six additional `-onlyobjs +light` passes matched 108/108
  decoded entries. ShineNative loaded the ten edits and all twelve
  relit archives. Ordinary updates keep the existing texture table.
- [x] Replay linked v50 texture registrations during full-source edits.
  Nine rooms with cross-pack cycles, self-links, filename suffixes,
  SES overrides, inline brushes and a patch matched all 252 serial
  Wine entries over two successive updates. All 18 Windows GNU/Wine
  archives matched Linux byte for byte. `original_linked_textures`
  pins the self-link and three-frame cycle through both updates.
- [ ] **Options and failure paths:** all 94 stage-specific spellings were
  audited. Test interactions among CLI overrides, repeated stages, INI
  defaults, filters and standalone passes. Check diagnostics, exit status,
  generated sidecars and output preservation.
- [x] Match legacy `-onlyobjs` with fog, junction, leak and v51 seam
  switches, plus `-ignoreleak` with `-leaktest` in both orders and
  across repeated stages. Both originals accepted all 26 edited-spawn
  builds, including four classic rebakes. With the sealed and open room
  controls, all 40 successful archive pairs matched 568 decoded entries;
  Windows GNU under Wine reproduced every Linux archive byte. All 16
  portal and leak files from fresh BSP passes matched. Rust preserved
  all 26 pre-existing edit portals that the originals removed. On both
  open-room `-leaktest` controls the originals exited 0 and Rust exited
  1; both wrote the same trail and no SLV. Portable conflict checks
  remain enabled. See `legacy_object_edits_and_ignored_leaks_accept_bsp_flags`.
- [x] Skip unterminated INI headers in legacy mode for both stage and
  directory lookups. A broken header leaves the preceding section active;
  `[]` ends it. Portable builds retain the line-numbered error. Across
  v50 and v51, 56 BSP/LIGHT builds matched 896 original entries.
  Windows GNU under Wine reproduced all 56 Linux archives byte for
  byte. ShineNative loaded all 168 original, Linux and Windows GNU
  archives. Another 28 serial BSP probes
  matched 392 entries. Both originals resolved `Source/dirtest.map`
  through the valid `[Directories]` after a broken header; Rust matched
  all 28 entries and both raw portal files using a fresh output name.
  The earlier parser rejected 18 of these 84 stage probes. All 34
  release CLI and compiler-switch tests passed.
- [x] Reproduce explicit v51 patch spacing failures on the TrenchBroom
  room built at 8 units. With the matching SPRT1, serial Wine rejected
  an INI or CLI override of 16 in classic, volume and `-vol -tracelight`
  modes, returning 1 without modifying the BSP. `--legacy-bugs` now
  checks the requested grid before trying any alternate spacing. Keep
  recovery for portable edits and library calls without spacing. The CLI regression
  also checks repeated stages, CLI precedence and existing output files.
  At `aaab7a8f`, Linux and Windows GNU/Wine reproduced all six exit
  codes and error categories. All nine successful relights matched
  144 decoded Wine entries and were byte-identical across platforms.
  ShineNative loaded all 27 archives. All 191 focused release tests,
  strict Clippy and the ARM64 macOS and Windows MSVC checks passed.
  Another 18 mismatched relights reproduced the original errors on
  both platforms with `-notrace`, `-nosurf`, `-extra`, `-extrawide`,
  `-nogrid -novertex` and one bounce. All 33 original relights kept
  their 376-byte SPRT1 files unchanged, including the failures.
  Adding `-samplesize 8` to the 18 cases overrode the INI and matched
  all 288 decoded Wine entries on Linux. ShineNative loaded all 36 files.
- [x] Check `-onlyobjs +light` after changing the room light from 300
  to 101. At 8 and 16 units v51 Wine removed the existing `.spt` and
  wrote the object edit before LIGHT. Both volume modes then failed
  at `LoadPortals`, ahead of any grid check. Classic LIGHT succeeded
  at 8 and rejected 16. Linux and Windows GNU legacy replay reproduced
  the successful archive's decoded entries and all five error categories
  and exit codes. Rust preserves the sidecar and withholds partial output.
  Portable VolumeRelight still reconstructs portals. Splitting the
  legacy edit and LIGHT into two commands matched all 14 edited entries
  and all 32 relit entries after restoring Wine's matching `.spt`.
  ShineNative loaded all four relit levels.
  On both fast-VIS and already volume-lit inputs, all six Wine volume
  failures (default, `-tracelight`, one bounce) left byte-identical
  copies of the corresponding objects-only output.
  Linux matched all 66 decoded entries across the four successful
  object edits and classic rebakes, plus the six failure diagnostics.
- [x] Compare v51 `+bsp +vis -fast` with and without `-delprt`.
  Seven successful builds on Linux and Windows GNU matched 115 serial Wine entries.
  Deleting portals before volume LIGHT caused `LoadPortals` with
  default settings, `-tracelight` and one bounce. Each Wine failure
  left the same decoded entries as the successful VIS-only build.
  Rust legacy mode runs BSP and VIS before reporting the failure,
  withholding the partial level. Portable mode keeps portals in memory.
  All seven Linux/Windows GNU archive pairs were byte-identical.
  ShineNative loaded all 15 lit outputs across the three compilers.
- [x] Check standalone `+vis -fast` on an existing three-cluster BSP
  with the same ten `-delprt` and LIGHT combinations. Linux and
  Windows GNU each matched 119 decoded Wine entries in seven successes
  and all three `LoadPortals` failures. Rust keeps both inputs on failure.
  The seven cross-platform archive pairs were byte-identical.
  All 35 release switch, relight and VIS regressions passed.
  With exact VIS, malformed text and a mismatched cluster count failed
  before checkpoint creation. Valid text saved four rows, reused all
  four on retry and then reported `LoadPortals` both times.
- [x] Verify the legacy v51 CLI default on a room packed at 8 units.
  Wine used 16 when `ShineMap.ini` was missing, `[LIGHT]` was empty
  or `LMResolution=0`. A zero or negative `-samplesize` selected 1.
  All three lighting modes rejected both spacings. Supply `-samplesize 8`
  to relight this BSP or use portable recovery.
  Linux and Windows GNU matched all 18 error categories and exit codes
  and all 48 decoded entries across the three successful overrides.
  Removing the room patch gave 15 successful Linux relights matching
  240 Wine entries. Empty, zero and explicit 16-unit INI settings
  agreed. Selecting 8 changed 4,027 lightmap bytes in volume mode
  and none in classic or `-vol -tracelight` mode.
- [x] Repeat black `RgbStyle 'Fixed' (0 0 0 1)` flares with unit scale.
  Six identical inputs and six world `message` edits per version
  changed only `SObjects` within each compiler. Wine v50 produced
  six unwanted switched rectangles and 1,458 style bytes. Rust stored
  black and omitted those styles. ShineNative loaded all 48 archives.
  `black_flare_keeps_zero_rgb_without_switched_lighting` checks black
  and red controls through both combined and standalone LIGHT, with
  and without legacy mode in both formats. It needs no game assets.
  All 15 asset-enabled release draw tests passed, as did strict Clippy
  and the ARM64 macOS and Windows MSVC cross-checks.
- [x] Repeat the v51 seven-row patch at Y=48 through 54. All twelve
  Wine runs exited with code 5 after writing identical 376-byte SPRT1
  files, including BSP alone. Four default and four single-worker BSP
  runs with serial zero-bounce volume LIGHT produced identical Rust
  archives. ShineNative loaded all eleven lit Rust outputs, including
  classic LIGHT and one and two bounces. No original SLV was written.
- [x] Repeat `v51fogbox` six times and edit only the world message
  eight times. Wine wrote −393 on every repeat and four distinct side
  indices across the edits. All other fields matched Rust, which
  retained side 1 throughout. See [compiler notes](ShineMap-compiler.md).
- [x] Repeat v51 standalone VIS twice per mode. On a one-cluster,
  six-face room without portals, Wine faulted on both passage modes.
  The eight fast, fast-merge, direct and fast-delete runs matched all
  120 decoded entries. Rust gave identical archives in all twelve runs.
  `v51_zero_portals_keep_the_only_cluster_visible_and_audible` pins
  the 14 bytes of self-visibility and hearability.
- [x] Repeat fast VIS on `ht_dm2` and `ruscus58` (827 and 782 clusters).
  All four plain fast builds matched all 60 Wine entries. With `-merge`,
  including `-nosort` and `-delprt` variants, all twelve Wine attempts
  faulted and retained both inputs. Rust produced one stable archive
  per map across the six attempts, deleting the sidecar only on
  successful `-delprt` output. No Wine merged rows were available.
- [x] Repeat `Site667 +light -extrawide` three times in one isolated
  v50 Wine stage. All three decoded hashes were `5daf0d8c317985b5`.
  Rust `-x87` with one and four workers produced identical archives
  (`c052d4775af718f8` decoded). The two implementations differed in
  317 lightmap bytes and in raw style tables and offsets. Masking the
  two edge columns on six receivers and expanding switched pixels
  reproduced `82a2f0aabe6f6e92` and 96,848 switched pixels in both.
  All five loaded in ShineNative. Earlier stages varied at the edges.
- [x] Repeat malformed SES on both originals and separate missing
  arguments from empty assignments. On Linux and Windows GNU the legacy MAP compiler
  matched all 588 decoded entries from 42 successful probes, rejected
  all 28 cases where Wine produced no level and preserved existing
  output in 70 retries per platform. All 42 successful archive pairs
  matched byte for byte. Rust returns a diagnostic and code 1 even
  when the original faults with code 5. Portable `Params` and
  `SurfLight` parsing stays permissive. See
  `legacy_malformed_effector_errors_preserve_outputs`.
  Wine logged access violations in all 28 failed fresh probes. In
  14 retries with existing outputs Wine kept the previous SLV byte
  for byte but removed the previous portal file.
  The 22 material unit tests, 27 asset-enabled switch and draw tests,
  `original_params_and_ini_boundaries`, `original_layer_and_flare_directives`,
  `original_site667_wide_interior_and_switched_pixels` and
  `recovered_v50_sources_both_compilers`, `original_effectlab_sections`
  and `original_linked_textures` passed.
- [x] Repeat missing-image UV probes with two identical inputs and
  two world message edits per case and format. The eight installed
  controls matched completely. All 24 missing-image cases matched
  outside the same eight UV components on four ceiling vertices.
  Wine consistently wrote positive infinity and NaN; Rust used finite
  coordinates from 0.5 to 4.5. Only `SObjects` varied with the edits.
  `missing_bare_texture_keeps_finite_legacy_projection` checks the
  portable error and both legacy formats without game assets.
  Adding fast VIS and classic LIGHT gave eight byte-identical Linux
  and Windows GNU archive pairs. ShineNative loaded all sixteen.

### Recover missing inputs and explain shipped-level differences

- [x] **Geometry:** check moving traces in the original engine and verify
  re-exported UV offsets, brush contents and leaf links. The four `konst`
  point discrepancies only reproduced in ShineNative. On `Orcstone`,
  144/288 point sweeps differed from shipped; all 864 box sweeps agreed
  within 0.01 units. See [Compiler fixtures](#compiler-fixtures).
- [x] Restore `Orcstone`'s four zero-thickness inline brushes after v50
  compilation with `--restore-inline-collision`. The editable MAP still
  omits them. All 1,152 original-engine sweeps on each of six restored
  archives matched shipped flags and travel within 0.000733 units.
- [x] Isolate `Summoning` brush 67 and restore its world leaf reference
  with `--restore-world-collision`. The original engine matched all
  22,680 local sweeps per restored archive on six BSP and lit builds.
  The unrepaired builds differed in 509 travel and 243 hit-content
  results. See [Compiler fixtures](#compiler-fixtures).
- [ ] **Assets:** locate matching `fenix.stx` and `sfx/diamond2cjumppad`
  for `ht_dm1`, `e1u1.stx` for `mining`/`trial` and `sunf2` for `ht_dm2`.
  Recheck material appearance with complete overlays. Seek original `Cross`
  and `PONR` model inputs (`viz01.smd`, `tank.smd`) and original `PONR` and
  `halls` MAPs; record which comparisons still require static recovery.
  The local search covered loose files under `NMG`, `NMG-archive`,
  `Shine-archive`, `htttest` and `duped_stx_textures`, plus the member
  names of 27 ZIPs, 15 RARs and two 7z archives, including `NMG-macOS.7z`.
  Neither `sunf2` nor `diamond2cjumppad` appeared in the 297 loose
  SES scripts or 216 STX files searched case-insensitively, or in
  154 archived SES and `sfx.stx` members from 17 packages. Nested
  archives and installers may still contain other versions.
- [ ] **Historical build settings:** explain the distributed `customs`
  difference of 41 PVS and four PHS bits and the 235-byte `ht_dm2` fast VIS
  difference. Check source, asset and worker revisions before changing flow.
  Compare fitted classic bakes against shipped lighting, especially the
  2,723 differing `halls` lightmap bytes also seen with Wine. Keep fitted
  options labelled as estimates until original commands are available.

### Validate gameplay and release builds

- [ ] **Both engines:** expand beyond the tested spawns and moving platforms.
  Compare collision, portal visibility, moving doors, lifts, triggers,
  switched lights, fog and team starts on reconstructed and community maps.
  Use matched simulation frames and fixed cameras to investigate residual
  crop differences. Compare equal bounce counts for baked lighting.
- [ ] **EffectLab:** extend [room coverage](ShineMap-audit.md#effectlabslv-test-map)
  and compare matched camera and gameplay captures after compiler changes.
  Track missing assets separately in `missing_assets.json`.
  The v51 lit section 2 and 3 references have three and two negative
  `SFog` side indices respectively. ShineNative's `parse_bsp_fog_volumes` in
  `src/frontend/map_view/types.rs` reconstructs each volume from the
  brush at byte 64 and its first six planes, ignoring the side at byte
  68. Matching native captures cannot establish how ShineEng handles it.
- [x] Compare fixed-time ShineNative snapshots of all 287 enabled bays
  (189, 200 and 202 shots in sections 1–3). Across both versions,
  all 1,182 original/Rust base pairs and 1,182 edited and rebaked pairs
  matched byte for byte as 640×480 PNGs. The light edit changed 136
  of the 1,182 Rust shots. These comparisons used the original levels
  from `Data/Maps` and the legacy renderer with software OpenGL.
- [x] Compare the three section spawn views in the original engine
  before and after the light edit, in both versions. All twelve pairs
  matched all 81 trace rows (22 fields each) including material time
  and weapon offsets. All 48 full 800×600 frames at 20, 23, 60 and
  80 matched. The six unedited controls were verified byte for byte
  against the original compilers' `Data/Maps` outputs.
- [x] Test those five sides in the original engine. Place the spawn at
  Y=40 facing each volume, changing only `SFog+68` between Rust side 2
  and the corresponding Wine value: FogN52 (−46160), FogN51 (−18367),
  FogN12 (−17194), FogWater02Green01 (−4859) and FogBloodRed01 (−18074).
  Pair runs by all 22 fields of all 81 trace rows, including material
  time and weapon offsets. All 20 full 800×600 RGB frames matched at
  frames 20, 23, 60 and 80. Unmatched clocks gave different pixels
  even on the same geometry. This covers the five exterior views only.
- [x] Compare standalone LIGHT and full-source object edits on all six
  centered Rust builds. Changing the first light from 540 to 137 with
  `--legacy-bugs --replay-textures` changed `SObjects` and appended
  70, 210 and 148 texture records respectively in each format. Adding
  LIGHT also changed the grid, lightmaps and vertices. All 330 decoded
  entries across 18 runs matched serial Wine. ShineNative loaded all
  36 archives. All 18 Windows GNU outputs matched Linux byte-for-byte.
  Fresh `effectlab/check_compilers.py` passed. Ordinary edits without
  replay retained the original texture table and matched every other entry.
- [x] Isolate the full gallery stack overflow to one `TessSize = 32`
  flag panel. Both stock compilers accept an outer X of ±10016 and
  overflow at ±10017. Rust retains real bounds in both modes.
- [x] Compare [three centered sections](../effectlab/README.md#original-compiler-comparisons)
  covering all 292 bays (287 enabled). All six raw portal files and
  194/198 decoded entries across 12 BSP and fast-VIS/LIGHT builds matched
  Wine. Only 13 negative v51 fog side indices differed in four `SFog`
  entries. ShineNative loaded all six lit Rust levels. These sections
  use different coordinates from the single full-length Rust gallery.
- [ ] **Native hosts:** run the [manual workflow](../.github/workflows/shinemap.yaml)
  on Windows MSVC and macOS ARM64. Link and run the executables, unpack the
  compiler and editor artifacts, and compare fixture archives with Linux.
  Cross-target checks and library builds alone do not exercise native hosts.
- [ ] **Stock TrenchBroom on Windows and macOS:** run all ten profiles,
  including paths with spaces, linked groups, edited patches, object-only
  updates, relights and checkpoint reuse. Check `.lin` loading, SES and OBJ
  previews, game launch and cleanup. Recheck the Linux v50 preview timeout
  warning and retain backup-based patch restoration until
  [TrenchBroom #5673](https://github.com/TrenchBroom/TrenchBroom/issues/5673)
  is fixed and verified.
- [x] **Verify the `e569fc7d` compiler packages.** Both asset-enabled
  suites passed with all four serial VIS reference roots configured
  (see [Community sources](#community-sources)). Formatting, strict
  Clippy, ZIP checksums and extracted Linux profiles passed. Native
  host checks remain open above. A separate release run at `8e39adcd`
  passed the expanded `Site667` and new `konst` wide-lighting tests
  in 1,390.24 s. Both checked the masked lighting, expanded styles and
  remaining archive fields. The subsequent checkpoint padding change
  passed 29 asset-enabled VIS unit tests, ten CLI/library VIS tests and
  the partial-row resume regression. At `10b095cd` the full asset-enabled
  suites passed 409 debug and 451 release tests. Each ran 24 groups
  with zero failures, ignored or filtered tests. The release run includes
  both wide-lighting regressions and predates the `2518bd5c` INI fix.

## Verification record

At `10b095cd`, Linux and Windows GNU under Wine passed all ten profile
commands and the zero- and one-bounce `PONR` references. The extracted
Linux profiles, three preview tests and all three ZIP checksums passed.
Both extracted executables resumed the one- and four-worker `konst`
checkpoints from paths containing spaces. Each reused 11,470 rows and
reproduced all 560,814 archive bytes. Both rejected either unused bit
set in the final row with a valid checksum, preserving the checkpoint
and leaving the output absent.

At `e569fc7d` the Linux and Windows GNU executables passed all ten
TrenchBroom profile commands and the zero- and one-bounce `PONR`
references. All three ZIP checksums, the extracted Linux profiles and
three preview tests passed. A second Linux build was byte-identical.
Two Windows GNU builds differed only in four bytes in the PE timestamp
and checksum fields. This is cross-compilation and Wine evidence.
At the same revision, 408 debug and 449 release tests passed. Each
suite ran 24 groups with zero failed, ignored or filtered tests.
Both used Gold `Data`, serial v50/v51 `customs` and `terzon01`,
`ht_dm1`, `ht_dm2`, `ruscus58`, MaxRoom, the community SPRT fixtures
and all three centered EffectLab sections.

The asset-enabled debug suite passed 403 tests at `aaab7a8f` and `3d965775`.

At `6d78c0c5`, Linux and Windows GNU/Wine passed the ten profile
commands and both `PONR` volume checks. All three preview tests and
SHA-256 checks for both binaries' ZIPs and the TrenchBroom ZIP passed.

The asset-enabled release suite passed 424 tests at `432ac845`,
436 at `2f410be2` and 444 at `3d965775` with all four serial VIS roots,
`ht_dm1` and the centered EffectLab sections. The last two runs each
had 24 groups and zero failed, ignored or filtered tests.

At `4ffebbbd`, 32 targeted release tests passed, including shipped
visibility, community merge counts, both collision restorations and
`Summoning` combined/standalone lighting. Formatting, strict Clippy and
ARM64 macOS and Windows MSVC cross-checks passed. Linux and Windows GNU
under Wine passed all ten profile commands and the zero/one-bounce
`PONR` references. All three ZIP checksums, extracted Linux profile
commands and preview tests passed. The extracted Linux and Windows GNU
executables reproduced byte-identical `Summoning` v50/v51 lit builds,
`Summoning` world restoration and `Orcstone` inline restoration.

At `5de05177`, all 32 mixed inline curve builds matched byte for byte
between Linux and Windows GNU/Wine. ARM64 macOS and Windows MSVC passed
release checks for all targets and library builds. The 58 recovered BSP
comparisons, exact curve VIS tests and filtered object checks passed.
All three package checksums and the extracted preview tests passed.

At `511a898c`, Linux and Windows GNU/Wine archives matched byte for byte
for all 24 two-boundary fog builds and nine lit variants. ARM64 macOS and
Windows MSVC passed release checks for all targets and library builds.
Ten targeted release tests passed, including the 58 recovered BSPs.
All three package checksums and the extracted preview tests passed.
At `5cb1db55` the asset-enabled debug suite passed 368 tests.

At `5cb1db55`, Linux and Windows GNU/Wine produced identical archives
for 24 sloped fog and 25 lighting fixtures. Every decoded entry matched
serial Wine. ShineNative loaded all 25 combined and 25 standalone lit
outputs. The 58 reconstructed builds passed, and ARM64 macOS and Windows
MSVC passed release checks for all targets and library builds.

At `ae88d451`, the 58 reconstructed builds passed, as did ARM64 macOS and
Windows MSVC release checks and library builds. Linux and Windows GNU/Wine
passed profile and `PONR` checks; all three packages passed checksums.
The asset-enabled debug run at `d79c4472` passed 365 tests, none ignored.

At `d79c4472`, Linux and Windows GNU/Wine passed the profile and `PONR`
checks. All three ZIP checksums passed, as did the extracted Linux profile
commands and three preview tests. ARM64 macOS and Windows MSVC passed
release checks for all targets and library builds. These packages predate
the v51 fog seam correction.

At `021e14c1`, all 362 debug tests passed in one asset-enabled run with
all four serial VIS reference paths. Linux and Windows GNU/Wine passed
the profile smoke tests and zero- and one-bounce `PONR` comparisons.

The `e226cc75` Linux and Windows GNU/Wine packages passed the ten profile
commands, zero- and one-bounce `PONR` comparisons and archive checksums.
The extracted Linux tools also passed three preview tests. ARM64 macOS and
Windows MSVC passed release checks for all targets and library builds.
At `e226cc75`, 359 debug tests passed in the full run. The only failure,
`terzon01_exact_visibility`, passed separately in 273.21 s after setting
the missing `SHINEMAP_TERZON01_V51` reference path. That accounts for all
360 debug tests across the two runs.
At `dacdd06b`, all 387 release tests passed with none ignored, including
the four serial Wine VIS comparisons for `customs` and `terzon01`. That
run predates the lit Deathmatch bend, the two-bounce `halls` assertion
and the mixed curve flag changes.

See the [compiler research and binary identities](ShineMap-compiler.md),
[SLV records](file-formats/SLV.md) and [guide audit](ShineMap-audit.md).
`/ShineMap_v50.exe` and `/ShineMap_v51.exe` are separate reversed imports.
The CSV exports can lag ongoing edits. Recheck uncertain fields before use.

## 1. Compiler foundation and object-only updates

- [x] Standalone Cargo package, CLI tests and CI builds for Windows, Linux and macOS.
  Rust 1.101.0 on Linux passed `cargo check --release --all-targets` and
  `cargo build --release --lib` for `aarch64-apple-darwin` and
  `x86_64-pc-windows-msvc`. Native linking and execution on those hosts
  remain unverified. Linux and Windows GNU (Wine) release executables
  passed all ten editor profiles and produced identical OBJ bytes for
  each of 114 installed SMDs.
- [x] Preview selected BSP → VIS → LIGHT passes with `--dry-run`.
- [x] Parse the recovered BSP, VIS and LIGHT switches, enforce stage order
  and check version-specific INI defaults. The Rust CLI deliberately rejects
  misplaced switches, unsafe paths and invalid worker counts.
- [x] Match 32 Wine builds with repeated area and point factors, including
  rounding the running power scale after each CLI multiplication.
- [x] Compare six v50 and fourteen v51 BSP + LIGHT runs with combined
  INI defaults and CLI overrides. `check_mixed_light_options` covers
  sampling order, repeated and zero scales, trace controls, volume
  aliases, filter switches, style thresholds and repeated `-samplesize`.
  All 320 decoded entries matched single-worker Wine.
- [x] Check SES lighting arguments on 59 successful original builds.
  Five cases per version originally differed: padded named colors,
  numeric assignments with extra words, missing `SurfColor`, empty
  `SurfLight` and parenthesized `MapTexture`. All 59 now match.
  Missing `SurfLight`, bare `SurfLight 30` and bare `LMRes 32` exited
  with code 5 in both originals and supplied no reference archive.
- [x] Read explicit `--ini` BSP, VIS and LIGHT settings and compare 28 builds.
- [x] Resolve bare map stems, installed and overridden asset directories,
  temporary paths, portal deletion, leak trails and fresh CRLF build logs.
  See [compiler options](ShineMap-compiler.md) for portable path rules.
- [x] Tokenize map source with line tracking, quoted strings, comments and lookahead.
- [x] Support bounded file-relative `$include` expansion and report include chains.
- [x] Read entities, ordered key/value pairs and classic brush faces with texture parameters.
- [x] Read `patchDef2` dimensions, control points and UVs in compiler order.
- [x] Check syntax with `ShineMap --check shinemap/tests/fixtures/brush.map`.
- [x] Write classic brush and patch source with `--rewrite-map`, preserving
  texture order and precision. Check repeat rewrites on 350 sources, both
  formats on six community maps and six original compiler runs under Wine.
  See the [parser tests](../shinemap/tests/map.rs) and the TrenchBroom
  room check in section 6.
- [x] Load loose STX dimensions and defaults, face overrides and selected SES flags.
- [x] Resolve v50 STX frame links, including cycles and indirect frames.
- [x] Check linked frames with SES overrides in seven additional Wine probes.
- [x] Map all 32 v51 `ShineMap` keyword entries at `004835f0` and the
  14 v50 entries at `004648a8`. Compare integer styles and resolutions,
  fractional emitter power, color clamping and partial vectors.
- [x] Resolve 74 named `SurfColor` entries and their multipliers in both versions.
- [x] Check unknown `ShineMap` keywords and invalid `LFType` in 12 Wine
  probes. Unknown keywords stop the current block; invalid filter types
  warn and allow later directives.
- [x] Read and write v50 SPCK collision archives, checking each decoded payload
  before output. Test compression, bounds and version checks.
- [x] Add VIS payloads to new and existing v50 and v51 archives.
- [x] Support v51 compilation, longer material names and lossless conversion
  for representable records. Round-trip all 31 installed archives byte-for-byte.
- [x] Assign inline model keys and switched light styles; serialize `SObjects`
  for ordinary source entities. See section 3 for brush and patch pivots.
- [x] Export editable entity source and implement standalone `+bsp -onlyobjs`
  on a fresh output path. Check inline model indices, counts and classes.
  [Round-trip tests](../shinemap/tests/slv.rs) compare original object text
  and verify untouched payloads after an edit.
- [x] Derive integer pivots from explicit origin brushes and reject changes
  to inline model origin strings in object-only updates.
- [x] Compare full-map collision planes per model and warn on changes to
  baked lighting inputs. ShineNative loaded 113 edited lit levels and a
  separately rebaked v51 edit.
- [x] Check patch controls, textured side names and projections, and resolved
  brush contents. Replaying the original brush filters let all 344 staged
  source maps reproduce the base archive byte-for-byte on unchanged updates.
  Adding an `item_health` to each changed only the decoded `SObjects`
  payload. ShineNative loaded all 113 edited archives with `SLighting`.
- [x] Check resolved surface flags, values and generated curve UVs with
  `--textures`, allowing the baked sky power override in both formats.
- [x] Combine `-onlyobjs +light` in memory. Test byte equality with separate
  edit and relight passes in both formats, visibility retention and a failed
  bake leaving the requested output path unused.
- [x] Check switched light rectangle count and atlas packing before writing.
  ShineNative loaded all 31 shipped levels after adding a light and running
  `-onlyobjs +light` with four workers, using `-notrace` on 30 levels and
  tracing on `blade.slv` to stay within the 256-page style limit.
- [x] Swap `ht_dm2` Deathmatch spawn origins `-96 1696 216` and
  `672 152 288` with `+bsp -onlyobjs`. Only `SObjects` changed in either
  format. Under the original engine DLL the first Baster trace at 1.10 s
  moved from `(-96,1696,213)` to `(672,152,285)`. All 219 edited trace
  lines matched between versions after excluding entity IDs. One initial
  v50 launcher run overflowed its stack before recording a trace; the
  same file completed on retry and in a second staging directory.
  Property-only exports cannot verify brush geometry.

## 2. First playable room

- [x] Build local planes and windings; clip convex brushes and reject degenerate,
  duplicate and mirrored sides. Test axial and distance snapping thresholds.
- [x] Compute bounds, area, volume and six ordered axial collision sides.
- [x] Intern paired planes across brushes and encode 20-byte `SPlanes` records.
  Adjacent cube tests check shared boundary indices and axial pair order.
- [x] Compare plane ordering and snapping thresholds against both originals.
  All 22 room builds matched every decoded record. Distances 16 ± 0.00999
  snap to 16, while 16 ± 0.01 and 16 ± 0.01001 remain distinct. A wall
  with slope 0.00446 snaps to X; 0.00447 through 0.00448 remain tilted
  because the normalized component is stored as a float before comparison.
- [x] Build the first world BSP, split structural brushes and classify opaque
  leaves using explicit flags. [Tests](../shinemap/tests/bsp.rs) sample a
  six-wall room, overlapping solids, a slope and a two-axis grid cut.
- [x] Compare the retained initial BSP for a 0.1-unit divider and final
  BSPs and portals for thin, tilted and mixed-content grid cuts. All 24
  decoded archive comparisons and 22 emitted sidecars matched both originals.
- [x] Compare first-pass trees separately on the same enclosed grid halls.
  Moving the only spawn inside a wall prevents the second pass without
  changing the brushes. All 24 v50/v51 builds matched every decoded Wine
  entry. `sealed_grid_halls_retain_wine_first_pass_without_a_seed` checks
  nodes, leaves and leaf brush references for five layouts per version.
- [x] Emit collision brushes, axial bevels, brush sides, nodes, leaves, leaf
  references and the world model to a [collision-only SLV](ShineMap-compiler.md#exporting-world-collision).
  [Offline traces](../tests/shinemap_collision.rs) hit all six room boundaries.
- [x] Generate planar faces, texture projections, vertices, indices and model surface spans.
- [x] Write a [minimal SLV](ShineMap-compiler.md#compiling-a-textured-room) with worldspawn
  and a player spawn. Render the room in both ShineNative OpenGL backends.
- [x] Check [ShineNative movement](../tests/shinemap_movement.rs), including
  spawn, gravity, jump, wall blocking and sliding into a corner.
- [x] Load both versions of the sealed TrenchBroom sample with the
  original game DLLs under Wine. Holding W moved the view from the
  ceiling/wall junction toward the wall in both builds. This was a
  visual movement check; collision distances were not instrumented.

## 3. BSP geometry and collision

- [x] Generate first-pass portals, flood from entities, fill unoccupied leaves
  and diagnose leaks with optional `.lin` output. [Tests](../shinemap/tests/bsp.rs)
  cover a sealed room, missing ceiling, player clip and absent seeds.
- [x] Clip sides into the filled tree, merge visible fragments and rebuild the
  BSP and portals. Number clusters, flood areas and insert detail brushes.
- [x] Compare portal geometry and cluster order on five community maps in both versions.
- [x] Match original v50 and v51 `.lin` bytes for five open-room probes,
  including reversed seeds, two exits and a second occupant in the same leaf.
  A sixth probe without seeds produces no trail. All twelve `--legacy-bugs`
  BSP builds match every decoded entry from Wine.
- [x] Compile detail, origin, area portals, fog volumes, sky, clip and
  ladder flags. `versioned_brush_flags_match_wine_leaf_links_and_fog`
  checks ladder contents (`0x20000000`) alone and with player clip,
  water and detail in both formats. These are compiler checks; climbing
  behavior needs separate runtime verification.
- [x] Emit world Bézier patches and inline brush models with pivot translation.
- [x] Build inline patches and move group and area portal geometry into the world.
- [x] Match version-specific `group_info` and `func_group` removal, including
  plane retention and object-only updates. Reproduce the planar terrain
  records observed in ten v51 group probes.
- [x] Check alphamap dimensions and temporary terrain cell blending.
- [x] Generate v51 procedural tree branches, share random streams across
  effectors and compare leaf references for repeated and distinct trees.
  [Tree tests](../shinemap/tests/terrain_tree.rs) include a root below the floor.
- [x] Check the original OpenGL client under Wine with a v51 depth-six
  tree at `(110,80,20)`, scale 32, `BarkN01` and `LeafN01`. Switching
  `Trees` from 0 to 1 on the same SLV revealed textured branches and
  green leaves, changing 73,039 pixels in a 380×380 crop. Both runs,
  both `FogN01` controls and both planar terrain builds reached 45 seconds.
- [x] Generate branch strips and leaf quads for classic lighting and grid
  tracing. Verify 24 Wine probes in both build modes, including the
  `NoTraceTrees` switch and a narrow trunk with large leaves.
- [x] Verify three sloped terrain brushes with a seventh clipping plane
  and explicit `MapTexture` against v51. All three archives match after
  restoring unused SPCK padding.
- [x] Split planar faces at convex fog volumes and write `SFog` records.
- [x] Embed rigid `map_model` meshes and link their vertices to open leaves.
- [x] Emit `map_effect` and planar world flares, including face references.
- [x] Emit inline flares. Compare door and rotating brush records with ShineMap.
- [x] Split patches at fog heights with consistent row or column crossings.
  Compare `-nofog` and `-notjunc` against the original.
- [x] Convert axial six-sided [curved brushes](../shinemap/src/slv/curve.rs)
  (contents `256`) to render patches, retaining source planes and texture
  records without adding collision solids. Set surface flags `8192` on two
  adjacent sides for a bend, or `16384` on four sides around an axis for a
  cylinder or all six sides for a sphere. Use plain `+bsp` for the `arc*`,
  `pipe*`, `bendxz`, `oval` and `patchpivot` references except `arclight`
  (`+bsp +light -threads 1`). Legacy v50 leaves inline controls in world
  coordinates. v51 subtracts the pivot even with `--legacy-bugs`.
- [x] Compare 87 curved MAPs per version. All 2,436 decoded BSP entries
  and 174 PRT1/SPRT1 files matched Wine. All unchanged object updates
  preserved their archives. Adding a divider to four rooms gave three
  clusters and two portals each; all eight exact VIS builds matched.
- [x] Match overlapping curve flags (`e226cc75`). Both versions count
  corners before rounds and prefer ordinary caps over alternate caps.
  All 1,008 decoded entries in 72 probes (34 distinct MAPs per version)
  matched Wine. Linux and Windows GNU/Wine archives were identical.
- [x] Support both five-side dome profiles, curve inversion and the legacy
  sphere and dome defects. See [curve flags](ShineMap-compiler.md#curved-brushes).
- [x] Build mixed 5×3 vaults and projected `32768` end caps.
- [x] Support alternate `262144` caps on axial brushes. Mark the ends of
  bends for a 3×3 outside grid, vaults for one 5×3 strip and cylinders for
  two 5×3 strips per end. The `cap*b` parity cases run with plain `+bsp`.
- [x] Reconstruct non-axial curve brushes from shared corners. All 116
  decoded BSP comparisons matched, including alternate bend caps in v51.
- [x] Compare combined and standalone classic LIGHT on 45 alternate bend
  cap cases, including the v50 +Y reversal and v51 unsplit rows.
- [x] Verify a sliding `func_door` in the original dedicated server
  under Wine. In a copy of the sample room without the patch, a
  `trigger_once` targeted the platform under the Deathmatch spawn.
  At speed 20, angle -2 and wait 2, Baster's Z reached 22 by 2.10 s,
  rose to 36 at 4.60 s and returned to 40 by 5.10 s. A `func_wall`
  control stayed at 40 after landing. All 110 trace lines per run
  matched the corresponding original compiler build byte for byte
  for both fixtures and both versions.
- [x] Compare `func_door_rotating` with and without a linked `trigger_once`
  on the same platform. With distance 90, speed 45 and wait 2, Baster
  reached `(82.8,103.8,40)` at 4.10 s and returned to `(104,79.1,40)`
  at 7.10 s. Without the trigger he stayed at `(104,80,40)` after landing.
  All 64 decoded BSP + LIGHT entries and all four 110-line original
  server traces matched the corresponding v50/v51 Wine compiler builds.
- [x] Verify `func_rotating` in the same dedicated server. With pivot
  `(80,80,28)`, speed 45 and spawnflags 1, Baster rode the platform
  through `(91.7,100.9,40)` at 2.60 s and `(56.9,73.5,40)` at 5.60 s.
  With spawnflags 0 or a `func_wall` control he stayed at `(104,80,40)`
  after landing. `original_rotating_platform_and_stationary_control`
  checks all 16 decoded entries for each case and version. All six
  110-line bot traces matched their Wine compiler counterparts byte
  for byte. The original-compiler v50 wall run required a retry after
  a launcher stack overflow before the first trace.
- [x] Repair T-junctions on nearby world and inline brush edges. Compare
  patch offsets, UV interpolation and deferred diagonal ordering with ShineMap.
- [x] Subdivide and weld alternate planar meshes for SES `TessSize`.
- [x] Apply `FogTess` to fog fragments with and without material subdivision.
- [x] Compare adjacent faces, offsets, narrow gaps, overlap, tilted walls
  and detail brushes in both versions. All 28 Wine builds matched every
  decoded entry and portal file. The flush structural pair produced 12
  surfaces and 48 vertices; a four-unit step produced 14 and 56.
  [BSP tests](../shinemap/tests/bsp.rs) also check split ties and bounds.
- [x] Check 62 contents and surface flag probes against both Wine versions,
  including high-bit contents and per-side fog. All decoded entries and
  portal files matched.
- [x] Emit `.spt` portal data for sealed brush worlds with `--export-portals`.
- [x] Honor `--legacy-bugs` in standalone portal export and `--check-leaks`
  while still reporting flood failures. Confirm 174 sealed curve builds,
  ten byte-identical Wine trails and two no-seed cases without trails.
- [x] Validate compiler option messages, CRLF success and failure reports,
  previews, leak trails, debug maps and classic occlusion masks. The portable
  log omits the original progress counters and elapsed-time output.

## 4. VIS

- [x] Load SLV and SPT independently; validate clusters and directed portals.
- [x] Implement fast visibility, full portal flow and sorting controls.
- [x] Accept the guide's `-level 4` option. On fresh `ht_dm2` sidecars,
  both original versions with `-threads 1 -level 4` produced their plain
  exact VIS results (122,794 bytes v50; 123,355 v51). Both `-fast` runs
  produced 161,255 bytes. Rust matched all four decoded tables byte-for-byte.
- [x] Compute visibility and hearability sets, compress rows and update
  `SVisibility`. Test a U-shaped corridor and offset doorways.
- [x] Compare decoded visibility with original one- and two-cluster rooms.
- [x] Compare corridor flows up to 68 clusters using original SPT files.
- [x] Export v51 SPRT1 with hints and oriented boundary faces. Match 79
  staged sidecars and two additional hint probes byte-for-byte. On six
  community sources without external textures, standalone fast VIS using
  each exported SPRT1 produced the same archive as combined v51 BSP/VIS.
- [x] Match 61 staged v50 PRT1 exports, including winding rotations and
  linked-list order on multi-block corridors.
- [x] Compare v50 `terzon01` exact VIS against serial Wine: all 524,562
  bytes match. Four- and eight-worker Wine runs produce distinct results
  on the same input. Set `SHINEMAP_TERZON01_V50` to the serial build root
  for the release test `terzon01_v50_exact_visibility`.
- [x] Compare v51 `terzon01` exact VIS against Wine: all 515,550 bytes
  match. The eight-worker BSP/VIS rebuild took 52.75 seconds and matched
  the 559,916-byte Wine archive after restoring unused SPCK padding.
  Two narrow portals need their first triangle for flow even
  though the widest triangle is used to validate the winding. Regenerate
  version 1 checkpoints for either input. A separate Wine v50 test with a
  tilted first triangle returned `0x03` for the first PVS byte, confirming
  the same rule for PRT1.

- [x] Skip unreachable v51 passage masks on partial checkpoint resumes.
  Removing the first 32 completed records from the 18,894-row `customs`
  checkpoint reduced six-worker resume time from 2.41/2.47 seconds to
  0.57/0.45 seconds. Both runs reproduced all directed rows and the full
  1,041,544-byte Rust archive. This measures resume consistency only.

## 5. LIGHT

- [x] Implement v51 `-vol` / `-new`, clipped lightmap samples and
  radiosity. The original uses a five-unit bounce offset and a gain of
  0.05. Compare sealed-room direct, one-bounce and two-bounce bakes.
  At `00463c1d`, multiply the stored point scale by the stored RGB
  magnitude before applying the double constant in extended precision.
  On `ht_dm2` at spacing 64, the second bounce from texel 40870 has
  power 156364710084608. Rounding the gain first gave 156364693307392,
  changing the number of clipping planes from five to four for one
  contribution to texel 14388. The corrected contribution matches the
  Wine watchpoint at `00460fd5` (576693.4375).
- [x] Traverse BSP portals during volume lighting, including a 138-surface
  hall, diagonal cuts, resampled patches, mesh self-shadows and backface
  culling. See [volume lighting coverage](ShineMap-compiler.md#volume-lighting-in-rust).
- [x] Handle reversed emitters for `Cull = None` and v51 `SurfLStyle`.
- [x] Compare all twelve alternate bend orientations with Wine before and
  after one volume bounce. Check small margin areas and fractional beam
  origins in [curve tests](../shinemap/tests/curve.rs).
- [x] Cast directional sky beams through portal and filter boundaries.
- [x] Preserve fractional beam power and keep volume casting active under
  `-notrace` and `-nosurf`. Check 10 fractional powers and 24 switch cases
  against Wine, including filtered panes and one bounce.
- [x] Preserve object order across styles and front-first emitter subdivision
  for volume lighting. Reversing two lights across a filter changes the
  lighting hash from `8682db543ae70e48` to `e1909083ec4e933e` in Wine and Rust.
- [x] Measure indexed facets separately and blend shared edges after margin
  filling. Eight adjacent-face Wine comparisons cover zero and one bounce.
- [x] Match all decoded MaxRoom records with `+bsp +light -vol -threads 1`
  and Rust `--legacy-bugs -x87`, including the secondary grid pass.
  Restoring unused padding reproduces the complete 161,486-byte archive
  and the `-area 0`, `-point 0` and `-area 0 -nofilter` variants.
- [x] Match all 16 decoded `ht_dm2` volume records. Back-first sky
  traversal (`004629f0`) fixed the last three of 933,888 lighting bytes.
  Stopping the planar seam search at the first incompatible facet
  (`0045d4d0`) fixed all four surfaces at the ramp/wall junction.
  `ht_dm2_volume_ramp_seams` checks their rectangles and the full atlas.
  `ht_dm2_volume_floats_match_wine` checks 220,560 world samples after
  stitching, before conversion to bytes. In surface order, the Wine
  FNV-1a hashes are `558594140b1866b6` for coverage and `92b16be8d8274cbd`
  for RGB. Keep asymmetric brush normals, round emitter areas once per
  fan (`00464338`), and resume each portal loop at `00462529`.
  Matching the x87 seam weights also fixed four saturated red samples
  whose blue peak had rounded up by one float step. Combined and
  standalone builds agree byte-for-byte on both maps. Rejecting clipped
  windings with back and on-plane vertices only (`0045c790`) fixed eight
  `ht_dm2` bytes and all 12 MaxRoom `-nostitching` bytes. ShineNative loaded
  both updated exact-VIS volume builds.
- [x] Preserve vertex-lit patch occluders and embedded model skin filters.
  Check alternate v51 patch row layouts in both directions and reject
  individual control UV changes before switching layouts.
- [x] Compare v51 area beams, emitting filtered patches and diffuse sky
  against Wine with zero and one bounce. Check secondary vertex and grid
  lighting separately from the volume lightmaps.
  Ten combined LIGHT probes matched every decoded record.

- [x] Build BSP and opaque detail shadows, with inline model origins.
- [x] Implement point, spot, area and sun/sky sources; test attenuation and shadows.
- [x] Match 26 original single-worker Wine LIGHT outputs for off-axis spots,
  coincident and missing targets, mixed case and attenuation flags 0, 1, 8
  and 9, including six saturated cone projections at intensity 18000.
  `original_spot_targets_and_linear_flags` compares every decoded
  entry for standalone and combined Rust builds with `-x87`, without VIS.
  Object-only edits check the first matching target using the archive version.
- [x] Apply SES sky defaults and `NoSkyLight`; compare four original sky fixtures.
  v50 LIGHT writes the length of diffuse sky RGB to the referenced
  `STexInfo` value (`00437ebd`), preserving links and name padding.
- [x] Sample surfaces and curves, including enhanced sampling and edge filtering.
- [x] Relight archived v50 and v51 geometry and test STX and SES emitter colors.
- [x] Compare point effect colors with shipped levels and test fixed-color flare styles.
- [x] Match the v51 16-unit minimum surface falloff distance and exclude
  world ambient from switched styles. Four standalone Wine LIGHT runs on
  Rust room BSPs match every decoded entry in both combined and standalone
  Rust builds (`original_close_light_and_switched_ambient`).
- [x] Match the order of nearby lightmap samples in each version, store ray
  splits as floats and accumulate polygon edge angles in winding order.
- [x] Trace structural and detail shadows from the same snapped world
  polygons in combined and standalone LIGHT. Original v50 `+light` and
  `+light -nosurf` differ at two RGB samples in `bsp_shadow_and_no_trace`;
  both complete lightmaps match with `-x87`.
- [x] Build indexed planar shadow triangles and combine matching pairs
  into quads. Reject degenerate triangles and test surface bounds. Reuse
  intersections of exactly coplanar facets in a leaf, preserving order
  when the leaf contains transmission filters.
- [x] Match v51 grid direction stores, color accumulation and final RGB
  scaling (`0043ea7f`, `0043eb50`, `00441f60`). Check saturated green
  and structural shadows in `maxroom_grid_shadows_and_saturation`.
- [x] Apply SES `LFType` Color, Alpha and ColorAlpha to world planar
  shadow hits during compilation and standalone LIGHT. Compare fixed alpha,
  normalized color, scale, sequence frame zero and per-pixel STX samples
  against v50. Grid point sources test blockage only.
- [x] Add `+light -x87` for the saturated red rounding observed with
  original `+light -threads 1` under Wine. Rust worker count is independent.
  Use this option for `filter*`, `lf*`, `pane*`, `v51light`, `v51border` and `v51point`
  references (`+bsp +light`, no VIS; add `-border` for `v51border`).
- [x] Subdivide patch UVs with the shadow mesh and filter each facet.
  Compare five materials on bowed and flat patches (`pane*`).
- [x] Preserve source texture indices on unshifted inline brushes, including
  repeated SES `NoLightmap` sides. `movinglf*` uses `+bsp +light -threads 1`
  in v50 and `+bsp +light -x87` in Rust. These door faces belong to a
  separate leaf and do not filter world light rays (`0043a3d0`).
- [x] Skip hidden emitter images during standalone LIGHT: `mining.slv`
  references an absent `e1u1.stx` on a brush side with no draw surface.
- [x] Trace indexed mesh shadows and light kind-3 vertices in both versions.
  Compare the dish at two rotations and a 23-surface player model.
- [x] Match v51 `-novertex`, `-nogrid`, their long aliases and
  `-noflarelights` on combined and standalone LIGHT.
- [x] Match `-nosurf` for meshes in both versions. Compare v51 `-samplesize`
  on planes and a bowed patch, plus `-stylesmin` on a dim light and flare.
- [x] Check filtered mesh seams, singular volume projections, directional
  sky portals and models crossing a leaf boundary against Wine.
- [x] Check reflected light and flare intensity in the original OpenGL
  client under Wine. In a six-brush v51 room with a 600-power light at
  `(66,74,105)`, one volume bounce changed 363 `SLighting` bytes and
  raised the page byte sum from 319364 to 320151. A 315×150 wall crop
  below the crosshair changed at 2,044 pixels by at most one per channel.
  With the facing wall set to `Flare1`, the same SLV rendered with
  `Coronas` off and on changed the RGB sum in a 40×40 crop around the
  glow from 229467 to 630383. All four clients reached 40 seconds.
  These are visual sensitivity checks, not reference pixel hashes.
- [x] Pack lightmap pages and style spans; test page rollover and switched lights.
- [x] Apply global `LMResolution` and material `LMRes` overrides. Validate
  archived rectangles and retain BSP layout during standalone LIGHT.
- [x] Bake grid samples and load a lit room in both ShineNative renderers.
- [x] Verify baked lightmaps, flares and grid lighting in the original
  OpenGL client under Wine. For the grid test, set `nolightcalc=0` in
  the staged `Shine.ini`, use the six-wall v51 room, spawn at `(48,80,80)`
  and set the light at `(66,74,105)` to power 600 and `_color "1 0.03 0.03"`.
  Only `SGridPoints` changed with `-nogrid` (18 records, all zero).
  Across three late captures per run, a 71×64 weapon crop had red sums
  of 425902–429047 with the grid, 226885–268831 without it, and
  415822–427497 on repeating the first build. An 80×112 wall crop
  stayed pixel-identical across all nine captures. All three clients
  reached 45 seconds. Weapon motion prevents exact frame comparisons.
- [x] Compare serial and parallel VIS/LIGHT archives, including patch lighting,
  switched styles and grid batches at 1, 2, 4 and 16 workers.

## 6. TrenchBroom integration and original-game checks

- [x] Recover editable brushes, inline pivots and patch grids via
  [`--decompile-map`](ShineMap-compiler.md#recovering-editable-geometry-from-a-v50-or-v51-slv).
  Check all 31 shipped maps; rebuild 29 through BSP, fast VIS and LIGHT
  and load all 29 in ShineNative.
- [x] Compare four recovered maps with their shipped counterparts in the
  original game. Rebuild `esut`, `ruiner`, `Site667` and `halls` with
  their stored formats, `--legacy-bugs`, exact VIS and classic LIGHT
  (`-x87`). The original dedicated server ran Baster and LR300 for
  12 seconds per map. All 876 trace records matched after excluding
  entity IDs. [ShineNative collision tests](../tests/shinemap_collision.rs)
  also checked 696 traces from the 29 Deathmatch spawns.
  All eight original OpenGL clients reached 40 seconds under Wine with
  `FullBright=1`. In 680×305 spawn-view crops, 600, 741, 9,454 and
  1,695 pixels differed respectively. Excluding pixels that changed
  between the last two captures of either run left 52, 38, 77 and 5
  differences among 206,649, 206,635, 183,413 and 205,655 stable pixels.
  These captures check visible layout and texture placement at one view
  per map. Animation phases were unsynchronized and baked lighting was off.
  Repeating with `FullBright=0` again matched all 876 bot records and
  all clients reached 40 seconds. Baked lighting visibly differed:
  126,759, 88,763, 66,495 and 197,548 pixels changed in the same crops.
  `halls` was substantially brighter (mean RGB 32.4/24.5/8.3 shipped,
  48.8/36.8/11.0 rebuilt). Original bake settings are unknown.
- [x] Estimate [classic LIGHT settings](ShineMap-compiler.md#approximating-installed-bakes)
  by varying point and area scales separately on installed BSPs, then
  compare the reconstructed maps with exact VIS and `-extrawide`.
  The original game reached 40 seconds on all ten baked-light clients.
  All 1,095 dedicated-server bot records matched after excluding entity
  IDs. In the 680×305 spawn crops, `esut`, `ruiner`, `Site667`, `halls`
  and `PONR` differed at 705, 752, 20,266, 1,862 and 63 pixels. Excluding
  pixels changing between either run's final two frames left 48, 39,
  90, 943 and 63 differences. On `halls`, mean absolute RGB error fell
  from (16.87,12.51,3.00) to (0.12,0.10,0.04). These captures precede
  the quarter-step rounding fix below.
- [x] Preserve X and store Y/Z separately after the first supersampling
  offset (`0043bc2e` / `0043fde0`). This corrected the last red byte
  on `ruiner` surface 1348 and 14 of 42 bytes on the shipped `PONR`
  BSP. Test the original `ruiner` and three `halls` relights with
  `original_scaled_supersampling_on_shipped_bsps`.
- [x] Match classic filter projection (`00438b40` / `0043d4b0`) with
  normalized UVs, strict pivot selection and stored row operations.
  The second row's UV and the final two solved coefficients stay live
  for subsequent operations. `00439edf` / `0044147f` round T before
  wrapping and S after wrapping. This resolved all 28 remaining `PONR`
  lightmap bytes. Both normal and wide relights match single-worker Wine;
  wide also matches every shipped entry. Windows GNU under Wine and Linux
  produced identical wide archives for `PONR`, `Site667`, `esut` and `halls`.
- [x] Verify portable v50 `-stylesmin 5` on `esut` with `-point 0.7
  -extrawide -x87`. All 17,808 style record bytes and 67,920 style
  data bytes match the installed level. The original v50 compiler with
  the fitted point scale emits 37,824 and 303,975 bytes respectively.
- [x] Compare `Site667` wide sampling against two serial Wine bakes.
  At `0043b9c0`, the inclusive neighbor test permits column 256 on a
  256-column scratch buffer. The original runs differed in 14 lighting
  and 350 switched bytes, all in columns 126–127 of surface 415.
  Rust keeps scratch reads in bounds. Excluding those two columns on
  the six full-width receivers and expanding cropped styles by pixel
  gives identical base lighting and 96,848 nonblack switched pixels
  across both originals and Rust. Raw style rectangles still differ.
- [x] Apply the classic shadow sphere to patches and meshes before
  accepting facet hits (`004396f0` / `0043e160`). On `esut`, Wine
  reported patch 2's center `(0,-609,28)` and radius `40.3980179`.
  The ray from `(-4,-615,68)` toward `(0,560,116)` passes 40.40856
  units away. Rejecting that facet restored the light's `1.89653051`
  contribution and matched all 36 unfiltered RGB triples on face 158
  at `0043bf47`. All nine remaining `SLighting` differences disappeared.
  The legacy bake matches Wine and the portable crop matches all 20
  installed entries. Earlier reconstructed MAP runs with the portable
  crop on `esut` and corrected filters on `PONR` matched 438 bot
  records excluding IDs and ran through 40 seconds on all four clients.
  Respectively 48/206,668 and 63/207,400 stable crop pixels differed.
- [x] [Rebuild Cross](ShineMap-compiler.md#rebuilding-cross) with a scaled
  local model. ShineNative loaded the fast VIS and classic LIGHT build.
  With exact VIS and classic LIGHT, all 219 bot records matched the shipped
  map after excluding entity IDs. Both original OpenGL clients reached 40
  seconds; 1,647 pixels differed in the 680×305 full-bright spawn crop.
- [x] [Recover a rigid compiler input](ShineMap-compiler.md#recovering-a-missing-rigid-model)
  for `PONR` from its embedded `tank.smd` instance. Linux and Windows GNU
  under Wine produced identical SMDs for `PONR` and `Cross`. ShineNative
  loaded the v51 exact VIS and classic LIGHT rebuild of `PONR`. Both
  original clients reached 40 seconds, all 219 bot records matched after
  excluding entity IDs, and 60 pixels in the 680×305 full-bright spawn
  crop differed by one channel step at most.
- [x] Compare recovered `PONR` with a fresh original v51 one-bounce
  volume bake. Combined Rust BSP, exact VIS and LIGHT matched all 17
  decoded entries of the original standalone relight. Both original
  OpenGL clients reached 40 seconds with baked lighting enabled. The
  680×305 spawn crops were identical, and all 219 bot records matched
  after excluding entity IDs. Windows GNU under Wine also reproduced
  both Linux standalone archives byte for byte at zero and one bounce.
- [x] Restore standalone volume portal bounds from the root `SNodes`
  record, removing the eight-unit padding before rebuilding the portals.
  At `PONR` surface 227, pixel (30,20), the third Wine contribution at
  `00460fd5` clips to Y = −1024. Using the full brush extents instead
  moved the edge to −1024.000122. The zero-bounce comparison at `0045ea94`
  improved from 547,222 to 548,100 matching RGB triples. Fractional
  root bounds can still lose precision in `SNodes`.
- [x] Match all 548,104 world coverage values and RGB triples on recovered
  `PONR` before quantization in combined and standalone zero-bounce LIGHT.
  The last four samples required x87 intersection rounding on the water
  patch and limiting the scan to the projected vertices' row range.
  `recovered_ponr_relight_preserves_combined_portal_precision` checks
  the Wine buffers in surface order.
- [x] Parallelize secondary beam casts and reuse polygon buffers. On a
  shared machine a four-worker `ht_dm2` one-bounce relight took 46.48 s
  before and 23.12 s after (33.30 / 23.91 s user CPU, 64,748 / 102,928
  KiB peak RSS). Both produced the same 1,033,762-byte archive. The
  room regression checks two bounces at one, two, four and eight workers.
- [x] Skip empty leading raster rows and reuse receiver clipping buffers.
  Four `ht_dm2` default-grid two-bounce relights with four workers
  (baseline, optimized, optimized, baseline) produced byte-identical
  949,207-byte archives. Mean peak RSS fell from 161,484 to 121,070 KiB
  (25.0%) and mean user CPU from 655.81 to 621.42 seconds (5.2%).
  Wall times overlapped on the shared machine (478–523 vs 472–518 s).
  Projected receivers still retain coplanar polygons during clipping.
- [x] Store one 128-bit edge mask per volume receiver row. The first
  and last set bits bound the scan, including the unmarked interior.
  The mask test covers all 8,256 nonempty column intervals on a page.
  In four alternating `ht_dm2` zero-bounce builds (new, old, old, new),
  mean peak RSS fell from 55,148 to 53,136 KiB. All four 1,108,221-byte
  archives matched. Wall times overlapped (18.09–21.49 s).
  The final implementation reproduced the previous 949,207-byte
  two-bounce archive with four workers (107,328 KiB peak RSS).
  All 48 volume unit tests passed, along with both `ht_dm2` two-bounce
  grids, `ruscus58` coarse and standalone relights, and the zero- and
  one-bounce `halls` and `PONR` references.
- [x] Rebuild all 31 installed levels with their stored versions, using
  `--keep-v50-contents` for v50 and recovered model inputs for `Cross`
  and `PONR`. All 36,348 surviving brush contents and 31 object entries
  matched. Unchanged full-source object edits reproduced every rebuild.
  Windows GNU under Wine matched Linux BSP bytes on `ruiner`, `Summoning`,
  `rng`, `run_ctf` and `dl` and accepted all five unchanged edits.
- [x] Compare all six Deathmatch starts in each of `ruiner` and `Summoning`.
  The original dedicated server ran the unmodified starts and five cyclic
  permutations of spawn origins via `-onlyobjs` on both shipped and rebuilt
  levels. All 2,628 bot records matched after excluding entity IDs. All four
  OpenGL clients with the original starts reached 40 seconds. Full-bright
  crops differed at 691 and 7,746 pixels respectively. Excluding pixels
  changing between either client's final two frames left 39 differences
  among 206,680 stable pixels and 62 among 199,553.
- [x] Rebuild `halls` with exact VIS and compare zero and one volume
  bounce against single-worker Wine on that BSP. The two runs initially
  differed in 925 and 766 `SLighting` bytes. Preserve partial patch
  matrices at zero pivots (`0045a310`) and interleave surface flares
  with area emitters (`00464970`). All 20 decoded entries now match
  in both runs. The combined one-bounce build reproduced the standalone
  Rust archive byte for byte. Original clients running that build and
  the Wine relight reached 40 seconds with baked lighting. Their 680×305
  crops differed at 1,679 pixels, including one of 205,655 pixels stable
  across both pairs of frames. All 219 bot records matched excluding IDs.
- [x] Repeat `halls` from independently compiled BSPs. After storing
  split intersections before snapping, all 16 BSP + VIS entries and
  all 20 entries of each zero/one-bounce relight matched Wine. At
  `0045ea94`, 280,531 zero-bounce world samples matched before
  quantization (coverage `abd67c589f2023d9`, RGB `6ea31d1310e01363`).
  The combined one-bounce Rust build and the original standalone bake
  matched all 219 bot records excluding IDs. Both original clients ran
  to 40 seconds. Of 1,699 differing pixels in the 680×305 crop, three
  were among the 205,642 stable across both pairs of frames.
- [x] Compare the two-bounce `halls` relight with single-worker Wine.
  All 20 entries matched (decoded hash `b138067b3c66fe88`), including
  1,228,800 lighting bytes. The patch seam and floor samples were
  `[255,229,127]` and `[254,200,18]`. Elapsed times under shared load
  were 6,280.62 s for Wine and 1,807.57 s for four-worker Rust.
- [x] Rerun `recovered_halls_volume_seams_and_flare_order` with compact
  receiver masks. The release test rebuilt BSP and exact VIS, then matched
  the Wine hashes and both samples at zero, one and two bounces. The
  entire test took 940.50 s.
- [x] Repeat the `PONR` two-bounce relight with the extracted Linux
  `e226cc75` compiler. Four workers took 1,311.64 s and reproduced the
  entire 1,760,929-byte Rust archive (decoded hash `798c3c387db040ed`).
  The earlier binary predating the clipping fixes (`7a0ab084867a79c6`
  decoded) differed only at page 30, x=109, y=23: red 254 instead of 255.
- [x] Confirm the standalone `PONR` two-bounce bake against v51 Wine.
  The single-worker retry finished in 10,612.77 s after an initial 7,200 s
  timeout. All 17 decoded entries matched the packaged compiler, including
  all 2,506,752 `SLighting` bytes. Wine confirmed red 255 at offset 1,483,719
  and `[255,255,255]` on surface 4494. Only 698 unused name bytes and four
  header bytes differed. `recovered_ponr_exact_vis_and_interior_beams`
  passed in 1,280.26 s in release mode, matching the Wine hashes at
  zero, one and two bounces and both two-bounce pixel checks.
- [x] Run the reconstructed `halls` and `PONR` two-bounce Rust bakes
  in the original game alongside the original compiler's one-bounce
  references. Only `SLighting` changed (351,993 and 753,672 bytes).
  All four OpenGL clients reached 40 seconds and all 438 dedicated
  bot records matched byte for byte. Across stable pixels in the same
  680×305 crops, mean RGB channel values increased by 0.39 and 17.36
  respectively. This checks playability and the visible effect of an
  extra bounce; matching the original two-bounce bake is a separate test.
- [x] Compare the corrected v50 `prayer` and v51 `dem` and `Summoning`
  BSPs with Wine builds of the same reconstructed MAPs. All 657 dedicated
  bot records matched byte for byte. All six full-bright OpenGL clients
  reached 40 seconds. In 680×305 crops, pixels unchanged between the last
  two captures of each run differed across builds at 0/206,990, 26/206,321
  and 886/201,108 positions respectively. Captures used wall-clock
  intervals and did not correspond to identical simulation frames.
- [x] Play the divided `arc02` Deathmatch room with exact VIS and v50
  `-extrawide` or v51 `-vol -radiosity 2`. All 34 decoded entries matched
  Wine. ShineNative loaded all four files and matched 48 brush traces.
  Each original-server pair matched 110 bot records byte for byte. All
  four clients reached 40 seconds; both 680×305 crop pairs were identical.
- [x] Compare shipped `konst` with a reconstructed v50 `--legacy-bugs`
  build using four-worker exact VIS and classic `+light -x87`. The original
  dedicated server produced 219 byte-identical bot records. Both original
  OpenGL clients reached 40 simulated seconds with baked lighting. All
  207,400 crop pixels were stable between the last two frames of each run;
  4,892 differed between builds (mean absolute RGB error 0.04/0.04/0.03
  across the crop). The rebuild has 1,339 clusters versus 1,382 shipped,
  so the shipped visibility rows cannot serve as a direct reference.
  Rebuilt `SVisibility` was 455,242 bytes (FNV-1a `5b7ec297864bd036`).
- [x] Repeat the `konst` comparison on the original engine with
  `FullBright=0`, `NoPortals=0`, software OpenGL, deterministic DM,
  no bots and a 40-second stop. Use the same 800×600 view and crop
  `[60,740) × [65,370)`. The default v50 `+light -x87` relights of
  shipped and reconstructed geometry have decoded hashes `00fff614812f4ac0`
  and `f7ecf7e98b0bc936`. Stock is `758c69a952ee0671`.
  - Capture every half second of wall time and retain the last twelve
    frames per run. Consecutive identical crop pairs reproduced 4,892
    differences (mean absolute RGB error 0.03819/0.03546/0.03067).
    Another pair gave 4,899. Excluding the union of 13 pixels that
    varied during any of the ten runs leaves 4,889 differences among
    207,387 stable pixels. Only three of the original 4,892 fell in
    that mask.
  - Replace only `SLighting` on the shipped BSP with its default
    relight. The crop matches the complete relight. Conversely, putting
    the shipped `SLighting` back into that relight restores the shipped
    crop. The swap changes 4,868 stable pixels, 4,867 of them in the
    original difference set, with 4,800 now exactly matching the rebuild.
    Comparing like-for-like relights leaves 90 differences (89 in the
    original set); summed absolute RGB error falls from 21,634 to 3,333.
  - Force every PVS/PHS row to include every cluster, keeping each
    archive's own cluster count. The shipped crop is unchanged. The
    rebuild changes one blue channel by one outside the original set.
    With both lightmaps filled with RGB (96,96,96), 58 stable differences
    remain, all within the 90 above. These controls cover one view.
  - Match 2,464 unique lightmap rectangles by material, type, dimensions,
    basis, sorted XYZ and rectangle-relative sample coordinates rounded to
    0.001. Against the reconstruction, 320,225 of 885,159 matched bytes
    differ as shipped, only 460 after default relighting. Copying these
    shipped rectangles into the rebuilt atlas leaves 690 stable pixel
    differences. The 400 unmatched rebuilt rectangles were untouched.
  - In an isolated diagnostic build, sample every 811th grid point
    starting at index 137. Confirm default samples against the complete
    relight. `-point 0.75` with default area scale matches all 3,648
    shipped bytes; 0.749 and 0.751 differ in 178 and 163 respectively.
    This estimates settings; it does not identify the historical command.
  - Before the v50 patch shadow correction, on the shipped BSP,
    `--legacy-bugs +light -point 0.75 -extrawide
    -x87` matched the vertices but differed in 7 of 2,954,952 grid
    bytes and 239,905 of 1,130,496 lightmap bytes. The stable crop
    differed in 3,022 pixels. Portable `-extra` with the same scale,
    `-stylesmin 5` and `-x87` differed in 2,045 stable pixels, 190,412
    lightmap bytes and 18 grid bytes. It retained 493 rectangles and
    31,458 style bytes. Portable `+light -point 0.75 -stylesmin 5
    -x87` with normal sampling matched all 207,400 final crop pixels,
    including all 207,387 stable pixels. All 505 switched rectangles,
    31,716 style bytes and every vertex matched. Of the 18 differing
    grid bytes and 117 differing lightmap bytes, maximum absolute
    errors were 2 and 32 respectively (decoded hash `ef540346347e66dc`).
    Legacy normal sampling at the same scale left 92 lightmap bytes
    on ten surfaces and seven grid bytes different. These form exact
    subsets of the portable differences. Legacy retained 1,710 switched
    rectangles and 197,952 style bytes. All three builds use 23 pages.
  - Rotating the starting vertex on 1,043 matched planar windings
    changed one pixel with normal lighting and none with flat lightmaps.
    Replacing base texture UVs at 135 matched vertices changed 45
    pixels, including 41 of the 58 flat-lightmap differences. It left
    83 differences against the default relight of the shipped level.
  - On surfaces 1940, 2161 and 2193 the default MAP points round
    `abs(normal.x)` up from 0.707106769 to 0.707106829 while
    `abs(normal.z)` stays at 0.707106769. This changes texture axes
    from XY to YZ. `--preserve-axes` adjusts 23 faces and restores
    both original projection rows on all three surfaces in both
    formats. Of 12,365 unambiguous vertex keys shared by shipped,
    default and adjusted v50 BSPs (case-folded material, type, basis
    rounded to 0.001 and exact XYZ), base UV mismatches fell from 107
    to 15. All 92 corrections were on `tech_2/t2_2f4z`.
  - At `8e5ceb5f`, `konst_diagonal_texture_axes` pinned the adjusted MAP
    (`ec0b3d509c037b8b`), decoded v50/v51 BSPs (`496ce0547d36996b`,
    `b2260cb8caa39e39`) and raw portals (`97291a8e0837f1bf`,
    `4a8a918656c6e5d0`). Two PRT1 and six SPRT1 lines differ from
    the default export. Keep the 1,339-cluster exact VIS timing
    comparison on its original input. The first v51 Wine attempt
    faulted while scanning effectors; the short-path run with an
    initialized prefix completed and matched.
  - The adjusted v50 `+bsp +vis -fast +light -x87` and uniform-96
    control loaded in ShineNative and the original OpenGL client.
    Against the shipped BSP relit at default settings, 75 previously
    differing pixels matched and eight new differences appeared.
    Summed absolute RGB error fell from 3,333 to 1,758. Eleven of the
    23 differences persisted with both lightmaps set to uniform gray.
    The other twelve differed by at most two per channel.
    Forcing all clusters visible changed zero stable pixels on the
    adjusted build with either atlas. Separately, transferring the
    default relight's matched rectangles onto the *unadjusted* rebuild
    changed 22 pixels and left 68 differing from the relit shipped BSP.
  - Identify candidate faces using four captures per build with
    three bits of `surface index + 1` encoded as RGB lightmap channels
    per capture. Confirm the results by changing specific fields.
    Restoring only the center vertex records of fans 232, 804 and 817
    from the relit shipped level, correcting for atlas offsets, removed
    all ten large differences (1,737 of 1,758 total absolute RGB error).
    The face outlines agree but repeated corner counts and positions
    change the vertex average. Opposite-facing `Support_1/s1_3b4_64`
    faces 406, 978 and 984 overlap the corresponding `Tech_2/t2_2f4z`
    faces on the same planes. Preserve the compiler's triangulation on
    recovered inputs: these are diagnostic archive edits only.
  - Surface 1086 has identical vertex records and a single differing
    sample at rectangle (45,2), RGB (158,204,250) versus (160,207,254)
    on the relit shipped BSP. Replacing it removed eight more pixels.
    The remaining five differed by one channel unit each.
    Moving just the three centers without updating their UVs produced
    28 additional differences versus the complete center correction
    (20 under flat lighting). Rotating the starting vertex of face 683
    removed one of the five. Substituting face 940's original draw
    geometry and relit rectangle removed two more. Restoring 683's
    atlas coordinates on a separate copy of the corresponding page
    left just one blue unit at (52,215), adjacent to the temporal mask.
    These edits isolate the sources of error; the compiler never copies
    those shipped draw records.
  - On the default recovered BSP, replace just exact VIS with fast VIS
    after checking that all 14 unlit BSP entries agree. The only stable
    change was (52,215), RGB (2,11,13) to (2,11,12). Fast VIS added
    418,290 PVS bits in 1,339 rows and 42 PHS bits in 15 rows, removing
    none. Replacing only the PVS reproduced the change; replacing only
    the PHS left the crop untouched. The fast visibility payloads also
    matched on both adjusted exports. This comparison uses each MAP's
    own portals and does not establish exact VIS parity between MAPs.
    Swapping only PVS row 739 (122 added bits) reproduced the change
    in all twelve captures. The leaf spans (−1024,1024,400) to
    (−312,1496,616) and contains the spawn at (−336,1056,432).
    Testing only the upper 61 added cluster IDs made the blue value
    alternate between 12 and 13. The single-row result does not
    identify an individual destination cluster.
    `konst_diagonal_texture_axes` checks the expanded export's fast
    `SVisibility` against serial Wine (460,017 bytes, `a52ced6c7166acfb`).
  - Estimate the historical VIS setting by matching 809 unique,
    positive-volume leaf bounds between shipped and default recovered
    geometry. Require the bounds center to reach the same leaf in
    each tree, staying at least 0.01 from every split along its path.
    Of 654,481 ordered pairs, fast VIS differed from shipped in 272
    PVS bits and zero PHS bits; exact VIS differed in 120,831 PVS and
    28 PHS bits. All differences were visible or hearable as shipped.
    This favors fast VIS for approximating this bake. Equal bounds
    and interior points do not guarantee identical cell shapes, and
    the original command and 1,382-cluster portal file remain unknown.
  - Linux and Windows GNU/Wine produced identical adjusted MAPs for
    all 31 levels and identical `konst` BSP archives for both formats.
    Across the corpus, both Rust formats retained 36,348 brushes,
    2,222 patches and all shipped object entries. The first Wine
    staging used a dangling `Models` link for six maps. Correcting it
    to the installed `models` directory and repeating those twelve
    builds restored every missing mesh.
  - Of 62 adjusted BSPs, 49 matched Wine in full after decoding.
    Differences: 512 lightmap UV bytes on 92 unlightmapped planar
    vertices (`Summoning`, `rng`, `run_ctf`, both formats), 57 v50
    texture bytes on seven `LampFlareN90`/`CoronaN02` records used
    only by flares, and `esut` v51 fog brush 126 (side 5 in Rust,
    −26,779 in Wine). All 62 PRT1/SPRT1 files matched including CRLF.
  - Compare lightmapped planar vertices common to shipped, default
    and adjusted builds with the same matching rule above. In v50,
    1,429 UV pairs became exact and none lost an exact match among
    518,935 keys. In v51, 1,419 became exact and one lost its match
    among 518,324 keys. The latter is `af` surface 3321, where V at
    (1402.875, −1004.5, 65.625) moved by 0.0000002384 with identical
    projection rows. Maximum-component errors over 0.001 fell from
    1,751 to 334 in v50 and 2,073 to 667 in v51. These counts exclude
    vertices that changed position and ambiguous keys.
  - Surface 940 shows why lightmaps need separate verification:
    `abs(normal.z)` exceeded `abs(normal.x)` by one float step.
    The texture still dropped Z, while the lightmap switched from
    dropping X to dropping Z. Retaining the tie restored the shipped
    5×2 layout and all 48 basis bytes in both formats. The expanded
    option adjusts 61 `konst` faces (MAP `fbf6c8b621ed19c6` with the
    `Hired Team: Trial Gold` editor header).
    Decoded BSP hashes are `eb341efb47fd23de` and `97f2469db6d059f7`;
    both portal files remain identical to the earlier adjusted export.
    Default LIGHT now matches all 30 bytes of the relit face 940
    rectangle. The two red-channel differences at (154,298) and
    (156,298) disappeared. No other stable pixels changed: 21 remain
    with lighting, 11 under uniform gray. The fast-VIS lit BSP loaded
    in ShineNative (decoded hash `c8c0af0aab63ddba`).
  - Apply the fitted portable LIGHT settings to this legacy BSP and
    add its fast VIS via `--from`. ShineNative loaded the resulting
    19-entry archive (`e98a19011d95f102`). Against shipped, the
    original client crop differed at 22 stable pixels (summed absolute
    RGB error 1,644; maximum 73). Ten were the fan pixels; every other
    difference was at most one per channel. Both archives contained
    505 switched rectangles and 31,716 style bytes, but 240 style-data
    bytes differed. The legacy normal relight of the shipped geometry
    (`e7b1d86d2856da2f`) also reproduced the stable shipped crop.
    Match rectangles by the same 0.001-rounded keys as above: the
    default, texture-only and expanded exports shared 2,464, 2,470
    and 2,481 unique rectangles respectively with shipped. On the
    2,461 common to all four (884,994 bytes), 595, 476 and 476 bytes
    differed from shipped. Against the fitted relight of the shipped
    BSP those counts fell to 483, 364 and 364. ShineNative also loaded
    both earlier fitted reconstructions and the `-extra` relight.
    Against the shipped spawn view, the fitted default export with
    exact VIS had 90 stable pixel differences (absolute RGB sum 3,166).
    The texture-only and expanded exports with fast VIS had 25 and
    22 respectively (1,647 and 1,644). The three changes between the
    adjusted versions were at (152,298), (153,298) and (156,298).
  - Across 31 levels, compare the default, texture-only and expanded
    options with shipped lightmapped planar faces. Match unique
    case-folded material and exact boundary XYZ sets, excluding fan
    centers and repeated points. Among 109,179 v50 and 108,986 v51
    common keys, mismatched lightmap dimensions were 223→179→20
    and 239→195→39. Mismatched bases were 15,268→14,711→14,217
    and 15,286→14,731→14,242. The expansion lost no existing exact
    basis, dimension or texture projection matches in those sets.
    Sixteen previously matching vertex counts and seven matching fan
    center comparisons changed per format. Eleven v50 and 21 v51
    portal files changed versus the texture-only option. Both formats
    still retained 36,348 brushes, 2,222 patches and all object entries.
    In the expanded run 48/62 BSPs matched Wine completely. All
    differences were confined to 508 unused lightmap UV bytes on 92
    planar vertices, 59 v50 flare texture bytes and three v51 Wine
    fog indices (`Refinery` brush 98: −36,160; `esut` brushes 126 and
    362: −26,779 and −27,346). Rust wrote valid side 5 for all three.
- [x] Verify the [room](../shinemap/trenchbroom/room.map) in TrenchBroom
  2026.2 on Linux. Check PNG previews, save/reopen, face flags, projections
  and patch XYZ/ST. Include game/format comments in generated maps.
- [x] Supply [game configuration and FGD](../shinemap/trenchbroom/README.md)
  with 57 point and brush classes, selected flags, defaults and targets.
- [x] Compile v50 and v51 from the Linux editor with spaces in the filename,
  check existing-output errors and load both results in ShineNative.
- [x] Add FullVis, Objects and Relight alongside FastVis for both formats,
  following ShineRadiant's `Shine.se1`. Ran all eight profiles inside
  Linux TrenchBroom 2026.2 and loaded the outputs in ShineNative. On
  `room.map`, changing the light from 300 to 80
  changed only `SObjects` with Objects; Relight also changed `SLighting`,
  `SGridPoints` and `SVertexes`. On unchanged `ht_dm2` both update paths
  reproduced the complete FullVis archives in both formats.
- [x] Warn on export about nonzero patch parameters reset by TrenchBroom.
- [x] Recover zeroed headers from a backup with
  [`--restore-patch-headers`](../shinemap/trenchbroom/README.md#recover-patch-parameters-after-saving).
  Check the [#5673](https://github.com/TrenchBroom/TrenchBroom/issues/5673)
  reproduction and simulated resets of 2,222 decompiled patches.
- [x] Apply TrenchBroom layer exclusions to direct builds and diagnostics.
  Compare grouped and default-layer exclusion cases with Linux editor
  exports for both formats. Check a Save As with legacy text bytes.
- [x] Compare direct builds to Linux editor FullVis exports after creating
  a linked wall duplicate translated by 32 on X and moving a 3×3 patch
  by 16 on X. All four v50/v51 archives matched.
- [x] Edit a mixed Latin-1/UTF-8 message, rotate a linked wall 180° about Z
  and lower the center patch control by 16 in Linux TrenchBroom 2026.2.
  Both formats matched the FullVis exports after each geometry edit.
- [x] Launch both FullVis builds from stock Linux TrenchBroom using the
  [optional preview task](../shinemap/trenchbroom/README.md#play-after-compiling-optional).
- [x] Generate [static SES image previews](../shinemap/trenchbroom/README.md#static-effector-previews-optional)
  and check both flat and nested aliases in the stock material browser.
- [x] Export [rigid model previews](../shinemap/trenchbroom/README.md#rigid-model-previews-optional).
  Linux TrenchBroom 2026.2 loaded `monk.smd`, `level/rlauncher.smd`
  and `barrel_2b.smd` as untextured OBJ previews through the FGD.
  The exporter compensates for the editor's OBJ axis conversion.
- [x] Test v51 Volume and VolumeRelight inside Linux TrenchBroom. Changing
  the light from 300 to 80 preserved the base and matched the direct
  rebake. The original clients displayed the change. The packaged profile
  checks also cover checkpoint reuse and `.lin` coordinates after removing
  a wall. Linux and Windows GNU/Wine passed all ten commands at `e226cc75`.

## 7. Differential tests and regression maps

### Community sources

`Shine-archive/custom-maps` contains six QuArK level sources and eleven
`BotMaps` files. All six level sources pass `--check-geometry`. For each
build, overlay that map's `Data/` on Gold's `Data/` case-insensitively
in a separate directory, then pass `--textures Data/Textures --legacy-bugs`.
Five accompanying archives are v50; `ht_dm2` is a reconstruction.

| Source | Brushes | Patches | v50 BSP compared with accompanying SLV |
|---|---:|---:|---|
| MaxRoom | 105 | 0 | 618 surfaces in both; animated `site` first vertex UV matches |
| ht_dm2 | 1136 | 21 | 4227 legacy surfaces vs 4213 archived; matches the fresh v50 run below |
| customs | 1228 | 0 | 5071 surfaces in both |
| ruscus58 | 368 | 0 | 2373 surfaces in both; all 3864 plane records match |
| terzon01 | 465 | 0 | 2457 legacy surfaces and 1665 clusters in both |
| ht_dm1 | 1335 | 207 | No accompanying SLV; fresh partial-install comparison below |

`ht_dm1_partial_texture_install` uses the `ht_dm2` overlay without
`fenix.stx` and `sfx/diamond2cjumppad`. Both versions matched 17 of 18
entries from fresh serial Wine `+bsp +vis -fast +light`, including all
lighting, grid and world bounds. The 40 differing bytes per build were
confined to unused lightmap UVs on seven vertices of `fenixFog` surfaces
3484 and 3485 (page -1). Rust writes zeros there. World model bounds
now use the stored pre-bevel windings, as inline model bounds already did.

All five builds with references matched decoded `SObjects` and `SBrushes`.
All except `ht_dm2` matched `SLeafBrushes`. Keep these comparisons separate from exact compiler
fixtures: the original build settings and asset revisions are uncertain.

With the same overlay, fresh Wine `+bsp -threads 1` runs matched every
decoded legacy BSP entry on MaxRoom, `ht_dm2`, `terzon01`, `customs` and
`ruscus58` in both formats. All ten CLI `.spt` exports matched byte-for-byte,
including the four exterior walls touching open clusters in v51 `ht_dm2`.
Set `SHINEMAP_MAXROOM`
to a directory with `Data/Maps/maxroom.map`, `Data/Textures` and
`Data/Effectors` to run `community_maxroom_bsp`. Use the same layout
with `SHINEMAP_TERZON01` and `terzon01.map` for `community_terzon01_bsp`.
These comparisons include the edge IDs
left in reused T-junction scratch slots on unlightmapped split faces.
Legacy mode initializes those slots to zero once per build and carries
written values across models. The original
v50 `terzon01` also emits 13 faces without leaf references. Corrected
mode skips these faces. `customs` now registers inline brush planes before
the world BSP's 1024-unit splits. Set `SHINEMAP_CUSTOMS` to the overlay root for
`community_customs_bsp`. Clearing tiny components of rendered plane normals
before the second portal pass restored the remaining node and leaf bounds.

Precounting faces on each plane lets BSP selection stop counting crossings
once a candidate cannot beat the first highest score. In five alternating
release runs per binary, median v50 `--export-portals` time fell from 132 to
66 ms on `customs`, 29 to 21 ms on `ruscus58` and 57 to 35 ms on `ht_dm2`.
These measurements used fallback dimensions and preceded the portal rounding
fixes. They exclude VIS and LIGHT.

ShineNative loaded all twelve legacy `+bsp +vis -fast +light -threads 4`
outputs (six sources, both formats). Full-source `-onlyobjs` updates
with unchanged inputs preserved every archive byte. For `terzon01`,
isolated open leaves use parent bounds in corrected mode. Legacy mode
stores −31073 to 31073 in v50 and 99999 to −99999 in v51. Both versions of `ht_dm1`
loaded with fallback 64×64 dimensions; material appearance is unverified.

Decoded `SVisibility` matched MaxRoom with either VIS mode.
For standalone MaxRoom LIGHT on fresh original BSP archives, single-worker
`--legacy-bugs +light -x87` matches all 16 decoded entries in both
formats, including 196,608 `SLighting` bytes, 129,492 vertex bytes and
42,768 grid bytes. These comparisons use the overlaid textures and
effectors. Reloading the direct green channel before mixing ambient
light fixed the last four v50 grid bytes. Building planar
facets from the stored triangle indices corrected two RGB pixels per
version. The surface sphere rejects false hits far beyond thin triangles
on surface 350. `maxroom_grid_shadows_and_saturation` checks both effects.

On the original v50 and v51 BSPs for `ht_dm2` and `terzon01`, Wine
`+light -threads 1` and Rust `--legacy-bugs +light -x87 -threads 4`
with the same overlaid assets match all 16 decoded entries. The
`ht_dm2` regression checks complete lightmap, grid and vertex hashes
for both versions. Matching the original winding splits, separate grid
directions and non-peak red rounding fixed the remaining v51 samples.
In v50 the second sunlight trace, model-local vertex positions and
float stores between patch smoothing passes were also necessary.
For these four cases and both MaxRoom versions, combined Rust
`+bsp +light -x87 -threads 4` builds from MAP also matched the complete
Wine archives byte-for-byte with `--legacy-bugs --padding-from <reference.slv>`.
Only unused SPCK padding came from the reference. The tests compare all
decoded entries without copying padding. These comparisons omit VIS.
On isolated retries original `ruscus58` LIGHT completed in 549 s for v50
and 516 s for v51 with one Wine worker. Combined eight-worker Rust BSP/LIGHT
matched all 16 decoded entries (`0x43b7738ff890fcb4` / `0xceeb05b0c0010d59`)
and both whole files with trusted padding restoration. The release tests
`v50_ruscus58_combined_light` and `v51_ruscus58_combined_light` use
`SHINEMAP_RUSCUS58_MAP` and `SHINEMAP_RUSCUS58_TEXTURES`.
The release regression `ruscus58_standalone_volume` uses the same inputs
with v51 exact VIS followed by standalone `+light -vol -radiosity 0`.
At default spacing, all 17 decoded entries matched single-worker Wine,
including 1,474,560 lightmap bytes and 366,048 grid records. The two
1,514,622-byte archives differed only in 630 unused name bytes.
Standalone LIGHT took 211.84 s in Rust and 402.17 s in Wine, each with
one worker on a shared machine. One bounce on the same default grid
matched all 17 entries again (`SLighting` FNV-1a `9f14e55cc4d3c105`),
taking 248.20 s in Rust and 524.83 s in Wine. The regression also checks
the [changed-spacing case](ShineMap-compiler.md) independently.
The companion `ruscus58_coarse_volume` builds both BSP and LIGHT with
`LMResolution=64`. All 17 entries matched at zero and one bounce,
including the 393,216-byte `SLighting` pages (FNV-1a `72e865bdd6ea7311`
and `b80b6b8e8739b906`). Single-worker times were 176.88 and 230.55 s
in Rust versus 398.31 and 424.11 s in Wine.
On `customs`, standalone Wine `+light -threads 1` on fresh original BSPs
matches combined Rust BSP/LIGHT (no VIS) in v50 (`0x984f755c0dee0be1`)
and v51 (`0x6af0b4e5ce136637`). Both complete archives also match with
trusted padding restoration. The release `community_combined_bsp_light`
test uses `SHINEMAP_CUSTOMS`, `SHINEMAP_HT_DM2` and `SHINEMAP_TERZON01`.
Rounding the facet fraction before edge tests corrected both bright pixels
on surface 1188, covered by `community_group_and_pivot_order`.
Before indexed emission, 400,217 v51 lightmap bytes differed. Both versions
match every decoded entry of the pentagonal sky room in
`original_indexed_sky_lights` (standalone Wine LIGHT on Rust BSPs).

For `-extra` and `-extrawide`, both patch resampling passes store the
interpolated position and normal as floats, normalize the stored normal,
then store it again (`0043b6d0` / `0043f820`). The asymmetric canopy in
`original_extra_patch_sampling` exercises the underside in both formats.
Across the canopy and planar room, 20 Wine references matched all decoded
entries in both standalone LIGHT and combined BSP/LIGHT (40 comparisons).
On v51 `ht_dm2`, the same rounding change corrected 29 `SLighting` bytes
for `+light -extra -notrace -nogrid`. All decoded entries now match
(`0x86c2c42778ac6b7d`), as does the combined archive with trusted padding.
The same map with `-extrawide` and full shadow tracing and grid lighting
also matched all decoded entries (`0xd039433acd8d7bb6`) and the complete
archive with trusted padding. Both cases omit VIS.

`-extra` averages disjoint 2×2 blocks directly into packed rows. The
overlapping `-extrawide` filter retains its original traversal order.
With patch rounding fixed in both binaries, four alternating runs per
binary of v51 `-extra -notrace -nogrid -x87 -threads 4` produced identical
archives. Median user CPU time went from 5.50 to 5.17 s on `ht_dm2` and
21.25 to 21.10 s on `customs`; the latter difference is within run variance.

The CLI now selects up to eight LIGHT workers. With the same release
binary and original v51 BSPs, median standalone `--legacy-bugs +light
-x87` wall time across three runs per setting fell from 5.03 to 1.21 s
on `ht_dm2` and 10.34 to 2.38 s on `customs` versus `-threads 1`.
All runs produced identical archives for each map. Median user CPU time
rose from 4.27 to 4.44 s and 9.76 to 10.85 s respectively. Grid samples
also skip distant inverse-square lights before taking the square root
and normalize directions only after the light passes the shadow test.

For planar grids with at least 16 samples, LIGHT bounds the actual open
sample positions after nudging and excludes lights that cannot contribute
anywhere in that box. All twelve community archives matched the build
without this optimization. With four workers, median standalone release
LIGHT user CPU time across three runs per binary dropped from 5.79 to
4.90 seconds on v51 `customs` and 3.44 to 3.23 on v51 `ht_dm2`. These
measurements isolate the grid optimization from the parity changes.

LIGHT also rejects inverse-square lights whose maximum strength over the
sample box falls below the cutoff, and stores RGB after each contribution.
Compared with `19127cc`, including the additional structural shadow tests,
median four-worker standalone v51 LIGHT user CPU time across three runs
per binary went from 305 to 223 ms on MaxRoom and 3.14 to 2.23 seconds
on `ht_dm2`. `customs` regressed from 4.58 to 6.43 seconds. Timings use
fixed release binaries and identical input BSPs; the output lighting
changes with the improved shadow coverage and rounding.

For `ht_dm2`, v50 fast VIS on the fresh Wine portals reproduces the
combined Rust result. It differs from the distributed 161,255-byte
visibility table at 235 bytes. Moving groups before plane registration
previously reproduced the distributed table but diverged from Wine.
For `ruscus58`, exact VIS matches all 140,642 decoded bytes of the
community archive, both with the original v50 PRT1 and from Rust BSP.
A fresh original v50 BSP build reproduced the archived planes, nodes,
leaves, brush sides, surfaces and indices. All 2,821 portal records,
3,266 brush sides, 4,016 leaf-face
references and 2,136 texture records match the original BSP byte-for-byte.
LIGHT changes five sky records, matching the distributed texture table.
All 12,190 vertices, 2,373 surfaces and the complete index table
match in legacy mode. v51 matches all 5,640 plane records, including
an edge bevel just outside the 0.01-unit plane reuse tolerance. Set
`SHINEMAP_RUSCUS58_TEXTURES` to the overlaid texture directory and `SHINEMAP_RUSCUS58_MAP` to the
source file for `v50_ruscus58_planes_and_visibility` (VIS in release only).
Fresh Wine runs on the `ht_dm2` reconstruction match Rust's texture
tables in both versions (1,445 v50 and 1,594 v51 records), plus all
2,764 v50 planes and 7,887 v50 brush sides. v51 matches all 3,246
planes and 8,168 brush sides including edge bevels. Both versions match
`SModels` and `SBrushes` and emit the original surface count (4,227
v50 and 4,219 v51). Both index tables match byte-for-byte, as do
all vertex positions and normals. In v50 all 19,994 vertex records and
4,227 surface records match, including the animated Tablo materials and
patch lightmap rectangles. All decoded entries match fresh v50 BSP.
v50 matches all 7,019 leaf-face references; v51 matches all 6,999
after clipping patch triangles and testing subdivided grid points.
Set `SHINEMAP_HT_DM2`
to the directory containing `source.map` and `Data/Textures` for
`community_group_and_pivot_order`.
Using the fresh v51 sidecar with 3,415 boundary faces, Rust matched
Wine's complete `SVisibility` in default (123,355 bytes), `-merge`
(127,915) and `-merge -nopassage` (128,705) modes.
With `+vis -level 4 -threads 1` on the same per-version `ht_dm2` inputs,
the original compiler logs under Wine reported 41 seconds v50 and 17
seconds v51. Native Linux Rust wall times were 11.21 and 6.71 seconds.
These are individual runs using different timers, excluding Wine startup.
ShineNative loaded the traced v50 rebuild, and a full-source `-onlyobjs`
update with unchanged inputs preserved its archive bytes.

Coarse VIS now stores the six signed vertex extrema of each directed
opening in cluster order. When both planes are axial, two comparisons
replace two polygon scans. Oblique planes still use the full vertex
test. Both fast and exact VIS use this flood. On saved portal inputs,
median single-worker release `+vis -fast` user CPU time over five runs
per binary fell from 2.10 to 1.27 seconds for v50 `customs`, 107 to
64 ms for v50 `ht_dm2` and 171 to 103 ms for v51 `ruscus58`. All twelve
community fast VIS archives matched the prior Rust binary, including
five v51 runs with `-merge`. These timings exclude the exact clipping pass.

Flood, passage and cluster visibility tables now assign independent rows
to available workers. PHS compression consumes ordered batches of 16 rows.
On the same saved sidecars, eight-worker standalone fast VIS median wall
times across five runs per binary fell from 397 to 225 ms on v50 `customs`,
33 to 20 ms on v50 `ht_dm2` and 47 to 27 ms on v51 `ruscus58`. All twelve
fast VIS archives and both exact `ht_dm2` archives remained byte-identical.
These changes leave recursive exact flow and checkpoint numbering intact.

The LZSS tree now stores its 12,803 links in 16 bits each, reducing link
storage from 102,424 to 25,606 bytes on 64-bit hosts. In three passes
over 603 decoded entries from all 31 shipped levels, median encoder user
CPU time fell from 8.18 to 7.33 s. Comparing eight bytes per iteration
instead gave 7.40 s, so the scalar comparison remains. Every encoded
stream matched the previous implementation.

Combined builds can also compress independent entries concurrently.
With both changes, six alternating runs per binary of `+bsp +vis -fast
-threads 8` gave median wall times of 304 → 234 ms for v51 `ht_dm2`,
521 → 441 ms for v50 `terzon01` and 907 → 758 ms for v51 `customs`.
All 36 archives matched their respective baselines. Measurements were
under concurrent load and include BSP and FastVis, without LIGHT.

Standalone LIGHT checks matching compressed records before re-encoding
them. On v51 BSPs with `-x87 -notrace -nogrid -novertex -threads 8`,
median user CPU time across three runs per binary went from 1.70 to
1.59 s on `ht_dm2` and 5.63 to 5.42 s on `customs`. All archives matched.
With full tracing on already lit `customs`, median elapsed time went from
4.31 to 3.98 s for v50 and 2.96 to 2.63 s for v51. CPU differences were
smaller (14.65 to 14.58 s and 10.90 to 10.60 s). All twelve outputs were
byte-identical to their Wine inputs.
`reuse_only_matching_valid_lighting_streams` covers an alternate valid
dictionary reference, a same-length change and a damaged stream.

The first LIGHT scheduling change buffered up to three results per worker
for ordered grid and atlas output, reducing the queue size for switched
styles. Median
eight-worker standalone v51 LIGHT wall time across three runs per binary
fell from 2.27 to 1.98 seconds on `customs` and 700 to 634 ms on `ht_dm2`.
Both output archives matched the previous build.

With indexed shadows, LIGHT assigns surface jobs dynamically when the
uncropped RGB rectangles and their records fit an estimated 8 MiB budget.
It publishes results in surface order. Larger atlases use the bounded
queues above. The grid skips all 80 fallback probes when a single solid
leaf contains the entire 18-unit search cube.

LIGHT trace nodes fit in 32 bytes. Axial splits keep a ready-to-use `f64`
distance; oblique splits widen the original float normal for arithmetic.
Across four alternating runs per binary, four-worker standalone v51 LIGHT
median user CPU time went from 4.03 to 3.96 s on `ht_dm2` and 8.72 to
8.38 s on `customs`. All archives matched. On v50 `ruscus58` one pair of
eight-worker runs gave 295 and 293 CPU seconds, with wall time increasing
from 46.4 to 47.5 s under concurrent load. Its standalone output matched
all 16 original decoded entries.

At `97a7a3a`, four-worker standalone v51 LIGHT median wall time over five
runs fell from 2.50 to 1.76 s on `customs` and 1.01 to 0.80 s on `ht_dm2`
versus `6dd4034`. Median user CPU time rose from 4.99 to 5.56 s and 1.92
to 1.93 s respectively. These timings predate indexed emission and the
second sunlight trace. Vertex shading now schedules up to 128 vertices
per job and writes RGB in surface order. With the new emitters and sun
traces enabled in both builds, parallelizing just this vertex pass reduced
median four-worker LIGHT wall time from 2.180 to 1.929 s on `customs`
and 1.106 to 0.984 s on `ht_dm2` (three runs each, v51). Median user
CPU time changed from 6.866 to 6.874 s and 2.923 to 2.843 s respectively.
Both complete archives matched the serial vertex pass byte-for-byte.

Fresh original `customs` BSPs followed by `+vis -fast -threads 1` match
combined Rust BSP/FastVis in both formats. `community_customs_fast_vis`
checks all decoded entries (v50 `0x3b3a898d25587a84`, v51 `0x5218868e72ce9bca`).
Both complete archives matched with trusted padding restoration.
The release test also relights those FastVis builds against original
single-worker Wine LIGHT (v50 `0xfcd2010740409b7a`, v51 `0xe63b61e08726f128`).
Combined Rust BSP/FastVis/LIGHT with `-x87` matched both complete archives
with trusted padding. The first v51 Wine attempt faulted while scanning
effectors; a retry in a shorter staging path completed.

`community_terzon01_fast_vis` checks the same sequence on `terzon01`.
Fresh Wine BSP/FastVis matched both formats (`0xebffe498983dc910` /
`0x05907cf2ba0a977d`), as did the lit archives (`0x751d95a9da6910a3` /
`0x876af59ba4e9e2e1`). All four combined builds matched byte-for-byte
with trusted padding restoration, without using distributed visibility.

`ht_dm1_original_standalone_visibility` (release, set `SHINEMAP_HT_DM1_MAP`
to the source-only MAP) uses Rust BSPs with fallback dimensions and their
2,418-portal sidecars. Wine standalone `+vis -threads 1` matched all 879
clusters: v50 `SVisibility` 134,229 bytes (`0x4a17486a0902038e`), v51
134,253 bytes (`0x5d38b87bae2c5983`). Standalone Rust VIS matched all 16
decoded entries but appended visibility after objects. Combined legacy
BSP/VIS with trusted padding matched both Wine archives byte-for-byte.
This tests VIS independently of the missing `fenix.stx`.

The distributed v50 `customs.slv` has 2,620 clusters. Its `SNodes`,
`SPlanes`, `SLeafs` and `SLeafFaces` match the fresh Wine BSP. Fast VIS
on that BSP's PRT1 differs from the distributed PVS in 3,957,087 bits
across 2,602 rows. The earlier exact Rust build below differs in just
41 PVS bits across four rows and four PHS bits in one row. This supports
full visibility on the distributed map. Its build options and duration
are unknown, and the earlier Rust BSP has different geometry records.

In v51 passage construction, a portal whose first vertex is strictly
in front of every separator cannot be clipped away. Keep all sphere
tests and fall back to clipping when different vertices pass different
planes. In two alternating runs per release binary with four workers,
mean user CPU time through passage construction fell from 6.09 to 4.02
seconds on `customs` and 406 to 280 ms on `ht_dm2`. The passage mask
hashes matched in each pair. The benchmark stops before recursive flow;
this shortcut does not apply to v50.

The independent sphere and vertex tests now try the last rejecting
separator first. Clipping retains the original plane order. In seven
alternating runs per binary with four workers, median user CPU time for
the coarse flood and passage construction fell from 4.00 to 3.83 seconds
on `customs` and 236 to 226 ms on `ht_dm2`. Both mask hashes were unchanged.

Exact flow now classifies all four corners of a quad together and reuses
their distances on split edges. The general winding path still handles
larger openings and the original scratch limits. On fresh `ht_dm2` BSPs
and portals, median four-worker user CPU time over three runs per binary
fell from 16.89 to 16.24 seconds for v50 and 9.54 to 9.28 seconds for
v51. The complete archives matched. Wall times varied under concurrent
load. These measurements do not establish a speedup on `customs`.

Direct exact flow checks eight 64-bit words per branch when testing
whether an opening can add visibility. The scalar tail starts after the
last complete block, including when a parent has already consumed part
of the row. The passage-mask paths are unchanged. On v50 `ht_dm2`,
four-worker median user CPU time across three runs per binary went from
15.65 to 15.41 s, within the observed timing variation. The complete
archives matched on both `ht_dm2` and `ruscus58`.

Standalone exact VIS measurements on the same saved portal inputs,
before and after parallelizing exact flow (release build, four workers):
`ht_dm2` v50 took 15.1 then 5.2 seconds and `ruscus58` v51 took 45.9
then 16.5 seconds. Both complete archives matched their earlier Rust
builds. These are individual runs on a shared machine; the v50 inputs
predate the latest BSP rounding changes. `customs` exceeded a 250-second
exact VIS test budget with both serial and eight-worker v50 flow.
An eight-worker run with a longer limit completed in 859.1 seconds
while other tests ran. Its 1,329,779 decoded visibility bytes have
FNV-1a `754a06182cd33049`. ShineNative loaded the fallback-texture
build after `+light -notrace`. This is a Rust performance reference;
original exact visibility on this input remains unverified.

On the same v50 `customs` inputs, a cold eight-worker run with checkpoint
writing and grouped intersections took 1,065.0 s wall time and 1,613.5 s
user CPU under concurrent load. The visibility length and hash matched
the earlier run. These timings do not establish a cold speedup. Reusing
all 18,912 rows from the 45,770,890-byte checkpoint took 0.172 s and
reproduced the entire 1,026,871-byte archive byte-for-byte.

An instrumented eight-worker v50 `ruscus58` run spent 72.9 of 141.0
aggregate worker seconds waiting for earlier exact rows. The shared
queue now saves the traversal stack, visible bits and any already clipped
opening while waiting. A worker can resume another worker's traversal.
Tests force a pause at every depth in both formats and compare directed
rows with serial flow after preloading every fifth row.

With eight workers and two alternating runs per binary, mean elapsed
time went from 5.70 to 4.22 s on v50 `ht_dm2`, 13.66 to 8.34 s on v51
`ruscus58` and 39.21 to 39.43 s on v50 `ruscus58`. User CPU time rose
by 2–6%. Recomputing the last 96 rows of the earlier v50 `customs`
checkpoint took 149.8 then 133.9 s, with every directed row and the
complete archive identical. These shared-host timings vary substantially;
the partial run does not measure a cold `customs` build.

The shared queue alone completed a cold run on the same v50 `customs`
input in 1,082.1 s (1,820.6 s user CPU), matching all 18,912 directed
rows and the entire archive. Long v50 traversals initially cache up to 4,096
completed windows after 5,000 descents. Reuse requires the same directed
portal and both identical windings, with a subset of the previous
candidate bits. Each descent only removes candidates, and visibility only
grows. v51's sibling-dependent separator prefixes preclude this shortcut.
Suspending a traversal releases the cache.

v51 uses a stricter rule: both clipped windings, the incoming portal
and every candidate bit must match. A generation counter advances on
each newly visible directed portal. Only cache a completed visit if the
generation stayed constant, and require the same generation at lookup.
This preserves the sibling-dependent pruning and separator prefixes.
On the 782-cluster `ruscus58` graph, `-nopassage -nosort -threads 1`
finished 84 directed rows in a 30-second trial versus 16 without this
cache. The first 16 checkpoint records matched byte for byte. Rows
have different costs, so these counts do not measure whole-map speedup.
The complete single-worker Wine run took 3,626.44 s. Cached and uncached
Rust produced identical 423,072-byte archives. All 15 decoded entries
and 782 PVS/PHS row pairs matched Wine; the 532 differing bytes were
confined to archive padding. `ruscus58_v51_vis_modes` checks the
141,383-byte `SVisibility` result against FNV-1a `e9baaaf98f2fae2a`.
Four further single-worker Wine runs on that same graph covered default
VIS, `-merge`, `-merge -nopassage` and `-nosort`. All 60 decoded entries
and 3,128 PVS/PHS row pairs matched four-worker Rust. Each archive differed
only in 532 unused bytes. The regression checks all four visibility hashes
against the same SPRT1 input (`4fc9cd2702020c7a`).

The v51 slot index folds the possible-bit words with XOR so alternating
masks at identical openings can coexist. Hits still require full equality.
On the first 42 checkpoint records of `ruscus58 -merge -nopassage -nosort`,
paired serial runs used 101.22 and 129.31 user CPU seconds with geometry
alone versus 45.66 and 58.37 with the mask included. The other two
unsorted modes showed smaller differences. Cold serial runs matched all
5,192 merged direct, 5,636 direct and 5,192 merged passage records and
all three complete archives against the previous cache. These are Rust
comparisons; the 42-record sample was selected by checkpoint order.

On v51 direct flow (`-nopassage`) where merging removed portals, a
row reaching 500,000 window lookups grows to 65,536 slots if its mask
has at most 128 words. That limits mask payloads in the larger table
to 64 MiB per worker, plus headers and windings. In a cold single-worker
`ruscus58 -merge -nopassage -nosort` trial, the previous 16,384 slots
used 205.19 user CPU seconds and 32,724 KiB peak RSS. Testing 32,768
and 65,536 slots gave 174.72 and 141.90 user seconds, with peaks of
48,268 and 86,992 KiB. All 5,192 checkpoint records and the 421,332-byte
archive matched byte for byte. Timings vary with shared-host load.
The first 42 records showed little benefit for unmerged direct flow;
that mode, passage flow and v50 retain the previous limits.

Caching destination polygons clipped against the source plane showed
no consistent gain. Recomputing those 42 records took 34.06 and 35.59
user CPU seconds without the cache, 34.24 and 35.14 with it. All four
archives and the recomputed checkpoint records matched. On v50 `konst`,
the same experiment completed 406 and 414 additional rows respectively
in a 45-second CPU budget after resuming at row 3,095. Raising the v50
window limit separately to 65,536 slots increased peak RSS from 61,340
to 147,212 KiB and completed 3,081 instead of 3,095 rows in 90 CPU
seconds. Neither experiment changed the production configuration.

For a fixed amount of work on `konst`, resume a one-worker checkpoint
with 3,501 directed rows and stop after 150 more. Three interleaved
runs per binary on the same logical CPU gave median user times of
26.36 s for the existing algorithm, 27.79 s for normalizing pairs of
candidate planes and 27.92 s for caching rejected transitions keyed by
the two windings and destination. All nine checkpoints were identical.
Both slower variants were discarded.
Repeating the same nine-run protocol for dead-end pruning gave medians
of 29.34 s without pruning, 29.18 s looking one step ahead and 29.61 s
looking two steps ahead. All checkpoints matched. Neither variant
showed a consistent improvement.

Unrolling the three remaining pass-vertex tests for quad pairs in the
same 150-row `konst` comparison gave median user times of 30.137 s
for the baseline and 30.133 s for the variant. All six checkpoints
matched the independent serial prefix through row 3,651. The timing
difference was smaller than the spread of either binary, so the loop
was left unchanged.
Testing the first eligible source vertex separately for non-quad pairs
also gave no consistent gain (29.814 s baseline, 29.732 s modified).
All six checkpoint hashes matched the same serial prefix.
Specializing the clipper for triangles and pentagons gave 28.870 s
baseline and 28.850 s modified. The modified clipper lost the last
pair by 0.522 s and all six checkpoints matched. Keep the general
clipper for these windings.

The first single-worker Wine comparison for `-merge -nopassage -nosort`
timed out at 7,200 s after reporting 112 merged leaves, 168 merged
portals and 5,192 active portals. The retry completed in 14,084.58 s.
All 15 decoded entries and 782 PVS/PHS row pairs matched Rust; all 532
differing archive bytes were padding. The 144,958-byte `SVisibility`
hash was `187966eb991ae52a`. `ruscus58_v51_vis_modes` now covers all
eight combinations on the 782-cluster SPRT1 (`4fc9cd2702020c7a`).
The expanded four-worker release regression passed in 175.70 s.

With the cache, recomputing the last 96 rows took 52.0 s (85.2 s user
CPU), down from 133.9 s (253.8 s user CPU) with the queue alone. The
checkpoint comparison matched every directed row and the complete archive.
The first cold eight-worker run with this cache took 297.5 s (690.8 s
user CPU) with zero reused rows. All 18,912 directed rows and the full
1,026,871-byte archive matched the uncached baseline. These measurements
use the earlier common portal input, not a fresh original VIS reference.

Growing the table to 16,384 slots after 100,000 visits reduced a cold
eight-worker run to 164.24 s (551.22 s user CPU). A second cold run
took 120.36 s (505.26 s user CPU). Each comparison again
matched all 18,912 directed rows and the entire archive. A repeat with
the fixed 4,096 slots took 317.57 s (732.72 s user CPU). Growth is local
to each active traversal and releases its storage on suspension.

`--vis-checkpoint` saves exact directed portal rows for either version.
An interrupted four-worker standalone v50 `ruscus58` run left 3,031
of 5,642 rows after four seconds. Resuming with eight workers took
17.04 seconds and reproduced the original visibility hash. Reusing the
complete file took 0.031 seconds and produced the identical SLV. This
measures repeat builds; cold exact flow still has the cost above.

On `customs`, standalone v51 exact VIS with eight workers completed in
202.8 seconds using sparse passage masks. The 2,620-cluster graph would
require 469 MiB of dense mask words alone. ShineNative loaded the result
after `+light -notrace`. This run used fallback texture dimensions and
has no original v51 visibility reference.

The separate 2,610-cluster `customs` build with resolved textures matched
serial Wine in every decoded record. Set `SHINEMAP_CUSTOMS_V51` to the
Wine build root for the release test `customs_v51_exact_visibility`.
The 2,620-cluster v50 build also matched all 15 decoded entries from
single-worker Wine. Set `SHINEMAP_CUSTOMS_V50` to that build root for
`customs_v50_exact_visibility`. The original eight-worker run differs
from the serial reference; the distributed map's settings remain unknown.

For `terzon01`, set `SHINEMAP_TERZON01_V50` and `SHINEMAP_TERZON01_V51`
to the corresponding single-worker build roots. Each root must contain
`Bin/TempShineMap/<name>.spt` and `Data/Maps/<name>.slv`. Run all four
comparisons with `cargo test --release --locked -p shinemap --test vis_v51
-- --ignored`. The tests check the decoded reference length and FNV-1a
before starting exact flow, then compare every output byte to Wine.

### Compiler fixtures

- [x] Compare `collinear_opening_only_connects_direct_neighbors` and a
  control without the extra midpoint on the second opening. The control
  produced PVS bytes `07 07 07`; inserting the midpoint produced
  `03 07 06`. PHS stayed `07 07 07`. Test both inputs with `+vis
  -threads 1`, `-fast` and `-nosort` on both originals, adding
  `-nopassage` with and without `-nosort` for v51. All 48 PVS/PHS
  pairs and their offsets matched. This probe uses synthetic PRT1 and
  SPRT1 inputs; the full `Summoning` comparison below uses fast VIS.

- [x] Rebuild `Summoning` from the v50 export with both original compilers
  (`+bsp +vis -threads 1 -fast +light -threads 1`) and Rust
  (`--legacy-bugs`, `-x87`, four LIGHT workers). All 1,944 v50 and
  1,938 v51 PVS/PHS pairs matched. Before the fix, every differing
  v50 bit targeted cluster 188. Changing only the facing plane fixed
  VIS; changing only the classic LIGHT split normals then fixed 122/140
  lightmap bytes, 70 grid bytes per version and a 42-byte style-data
  length difference per version. The v50 Wine run with 16 VIS workers
  matched its single-worker repeat in all 20 entries.
  - 37/40 decoded entries matched exactly. The exceptions were 74/72
    unused vertex UV bytes and eight v50 effect texture bytes. Both
    original and Rust lit pairs loaded in ShineNative, as did the
    corrected Rust v50 build with world collision restored. That build
    matched all 22,680 original-engine sweeps excluding process pointers.
    `summoning_collinear_vis_and_classic_light` pins the deterministic
    Rust outputs.

- [x] Resolve v50 cross-archive link cycles before applying SES source
  flags. All 20 brush-only probes matched serial Wine, including changes
  in path case, backslashes, absent frames and a source already referenced
  by another chain. Keeping each explicit patch's pre-SES lookup index
  also resolved the three v50 patch cases. All 48 cross-archive probes
  across both versions and 24 additional repeated-patch probes matched
  every decoded entry. Another 16 builds interleaved two groups with
  a door and a `NoLightmap` effector. Retaining each curve side's
  original texture index matched all `SSurfaces`. After the cap fix,
  all 16 matched every entry and normalized portal file. Message edits
  changed only `SObjects`; 32 changed controls or curve flags were rejected.
- [x] Preserve generated UVs when an SES effector lacks a map image.
  The 16 grouped builds above plus 24 basic, 24 inverted, 56 unequal-axis
  and 54 vault/alternate cylinder builds matched all 2,436 decoded entries
  across both versions. All 174 unchanged `-onlyobjs` updates preserved
  the Wine archive byte for byte. `original_caps_without_effector_image`
  pins 44 of these BSPs and their updates using a 64×80×96 brush.
  At `865c1fe0` all 174 Linux and Windows GNU/Wine archives matched
  byte for byte. ARM64 macOS and Windows MSVC release checks and library
  builds passed. Native execution on those platforms is still open.
- [x] Accumulate planar and lateral cap UVs along each control row and
  column. All 72 further bend, vault and dome probes preserved unchanged
  updates and matched texture coordinates. The two 25 bends differed
  only in the first unused lightmap U (Wine 19, Rust 0); `-notjunc`
  removed it on v51. Another 26 slanted builds preserved updates but
  exposed both deferred edge indices and small cap projection differences.
- [x] Retain deferred patch line IDs under `--legacy-bugs`. All 72
  lateral and dome builds now match every decoded entry. The 26 slanted
  builds match all fields except texture U/V, with six complete matches.
  The 58 reconstructed BSP hashes stayed unchanged. At `865c1fe0`, the
  asset-enabled debug suite passed 373 tests.
- [x] Measure the original cap spans on sheared brushes. The complete
  image-less set (174 initial, 72 lateral/dome, 26 sheared) now matches
  all 3,808 decoded Wine entries and 272 unchanged object updates.
  `original_caps_without_effector_image` pins 78 builds, including the
  off-plane 25 bend. The shear adds Y minus 48 to X on each face point.
- [x] Compare 144 tapered, rotated and combined curve builds. The base
  measures 60×50, the tapered top 40×40, height 64, and the rotation has
  cosine 4/5 and sine 3/5. Matching the original corner addition order
  and independent cylinder spans raised complete matches from 130 to
  144 (2,016 decoded entries) and unchanged updates from 140 to 144.
  The earlier 272 still match. The regression now pins 92 builds.
  All 416 Linux and Windows GNU/Wine archives were byte-identical.
  At `45582131` the asset-enabled debug suite passed 374 tests.
- [x] Apply SES power after explicit patch lookup, including fractional
  intensity, repeated raw fields, curve conversion and shared wall
  records. All 40 v50/v51 BSPs matched 560 decoded entries and all 40
  unchanged updates preserved Wine archives. The matrix crosses four
  source flag/power pairs with no script, `NoLightmap`, `SurfLight`
  55 or 0.5, and 55 with `NoLightmap`.
- [x] Isolate `SurfLight = 55` across groups, door brushes, converted
  curves and explicit patches. All 86 combined builds and 86 standalone
  relights matched 2,752 decoded serial Wine entries. All 20 linked
  material message edits changed only `SObjects` and relit unchanged.
  ShineNative loaded all 212 files. Linux and Windows GNU/Wine produced
  86 byte-identical combined builds. `original_translated_door_light_sources`
  pins eight classic cases and a v51 one-bounce cap whose reversed fan
  contributes all 372 summed lightmap bytes. Four additional v51 volume
  runs with water kept the flood seed out of open space; Wine wrote
  BSP-only archives and failed to read the absent SPRT1.
- [x] Reproduce the missing SPRT1 error with an open ceiling and a
  blocked player start, each with `-vol`, `-vol -tracelight` and
  `-vol -nostitching`. All ten failures including the water cases now
  report `LoadPortals` and leave no partial output. Separate BSP builds
  and two successful classic controls matched all 172 decoded entries.
  The four v50 two-curve standalone relights also matched all 64 entries
  and loaded in ShineNative.
- [x] Compare v51 area lights spanning 998, 999, 1000 and 1137 units
  with default culling and `Cull = None`. Translated explicit patches,
  capped bends and world ceilings matched all 24 Wine builds and 24
  standalone relights (768 decoded entries); ShineNative loaded all 24
  relights. The inline controls have zero surface normals and lose their
  extra point light above 999 units. The ceilings still illuminate the room.
  At `7f8d0c20` all 48 asset-enabled volume unit tests and five targeted
  lighting comparisons passed. Windows MSVC and ARM64 macOS passed
  cross-target checks and release library builds.
- [x] Exercise flare `ColorScale`, fractional `SurfLight` and signed
  offsets on horizontal and tilted ceilings with identity, red and
  fractional RGBA colors. All 162 combined and 162 standalone v50/v51
  builds matched 5,328 decoded entries from single-worker Wine, including
  v51 volume lighting. ShineNative loaded all 162 relights.
- [x] Clip a tilted ceiling to a pentagon and target rounding boundaries
  in the flare displacement and reciprocal. The original 162 cases plus
  162 clipped cases match all 10,512 entries in combined and standalone
  lighting. The previous build missed 18 of 54 boundary cases.
  Linux and Windows GNU/Wine produced identical combined archives.
  ShineNative loaded all 648 combined and relit levels.
- [x] Apply flares to a `func_door` at three pivots with and without
  `NoBreakable`. All 54 combined builds and 54 relights matched 1,764
  decoded Wine entries. ShineNative loaded all 108 levels. Changing the
  door speed affected only `SObjects` in all 54 full-source updates.
- [x] Relight the grouped linked-material probes with and without
  `-nodetail`. Sixteen classic extra-wide and eight v51 one-bounce volume
  builds matched all 384 serial Wine entries. Message edits changed only
  `SObjects`; standalone relighting preserved every edited entry.
  ShineNative loaded all 72 combined, edited and relit archives.
- [x] Place a door between two `func_group` entities, each with a
  different capped curve and an explicit patch. All 16 BSP builds matched
  serial Wine and normalized portals. Unchanged updates preserved bytes,
  message edits changed only `SObjects`, and all 48 individual control
  edits failed with the correct world or inline model number. ShineNative
  agreed on 960 moving traces (480 hits). Eight extra-wide classic and
  four one-bounce volume comparisons matched Wine; ShineNative loaded all
  24 combined and standalone outputs.
- [x] All 32 world and `func_group` probes with a capped curve, explicit
  patch and distinct materials matched Wine's decoded BSPs and normalized
  portals. Half included a second, unsupported curve that both compilers
  skipped in compatibility mode. Unchanged updates preserved all archive
  bytes, message edits changed only `SObjects`, and 64 changes to controls
  or curve flags were rejected. The asset-free portable regression
  `filtered_group_keeps_explicit_patch_between_converted_brushes` checks
  seven patch surfaces after removing a preceding detail brush.
- [x] Interleave a curved brush and an explicit patch in a `func_door`
  with shared textures, explicit or brush pivots, optional world fog and
  `-nodetail`. Both formats previously reversed the surfaces in eight of
  16 cases each. All 32 rebuilt archives now match every decoded Wine
  entry and normalized portal file. Unchanged updates preserve the
  original bytes, target edits change only `SObjects`, and all 64 changes
  to controls or curve flags fail before output. ShineNative agreed on
  2,880 model-local traces (1,584 hits) across the three archive sets.
- [x] Raise the sloped fixture's lower fog plane to 51.25. With a top
  plane at 89.625 two v50 builds required a second split of an appended
  patch. All 24 builds matched model ownership, vertex and collision
  data, normalized portals and 5,280 model-local moving traces. Button
  target edits changed only `SObjects`. All 12 v50 and eight v51 builds
  matched every entry. Four v51 `-nowater` probes had `SFog+68` = −379
  in Wine versus 5 in Rust. Adding `message "a"` changed only `SObjects`
  and `SFog` in Wine, giving four complete matches with side 5.
  Nine additional lit probes (six classic extra-wide and three v51
  one-bounce volume) matched every decoded entry in combined builds and
  standalone relights. ShineNative loaded all 18 outputs.
- [x] All 24 single-cut sloped fog builds matched serial Wine after
  storing splitter distances and input normals as floats and rebuilding
  outside fragment normals. Two v50 cases required rechecking the
  zero-filled fragment against the same fog volume. The door origin was
  `(77,78,79)` and the button marker moved by `(7,−9,5)`. All unchanged
  object updates preserved archive bytes. ShineNative agreed on 5,280
  model-local convex brush traces, including 2,880 hits.
- [x] Compare a door and button, each with a brush and patch, against
  serial Wine in both versions. Three world patch cases (Z=X, Z=Y and
  Z=X with overlapping fog) × default, `-nodetail`, `-nowater` and
  `-nofog` gave 24 BSPs. Restricting the seam overwrite to legacy v50
  fixed four v51 builds. All collision, model spans, surfaces, vertices
  and newline-normalized portal files matched. 23/24 builds matched all
  entries; v51 overlapping fog with `-nowater` gave `SFog+68` = −382
  in Wine and 5 in Rust. On all 24 originals, unchanged updates preserved
  archive bytes, adding a button target name changed only `SObjects`,
  and moving controls between models failed before output. Omit `-nofog`
  on `-onlyobjs`; the archive already determines fog presence.
  ShineNative's `trace_convex_brush` agreed on 5,040 moving point and box
  traces (3,024 hits) across the original, rebuilt and property-edited
  inline brushes. This compares local convex hulls before game filtering.
- [x] Keep inline patches out of classic world shadow traversal. Sixteen
  flat `func_wall` probes (four origins × normal and extra-wide sampling
  × both formats) and nine lit mixed door/button probes matched all Wine
  entries in both combined builds and standalone relights. The latter
  include three v51 one-bounce volume builds. These tests predate the
  separate sloped fog fragment comparisons.
- [x] Reject v51 `-onlyobjs` edits that move every patch control by the
  negative pivot. A nested mixed door with `-nodetail` accepts property
  edits and rejects the move for both origin sources in both compatibility
  modes. Preserve v50's alternate world-space control interpretation.
  Across 16 serial Wine door fixtures (two versions × explicit/brush
  pivot × half-room fog on/off × `-nodetail` on/off), 15 BSPs matched
  every decoded entry. The remaining v51 `SFog` side was −1542290 in
  Wine and 1 in Rust. All 16 portal files matched after newline
  normalization. On the Wine archives all 16 unchanged updates were
  byte-identical, adding `targetname` changed only `SObjects`, and
  shifting the entire patch by `(−80,−80,−80)` failed before output.
- [x] Check `blade +light -notrace` against the 256-page runtime limit.
  Wine v50 faulted with the source SLV intact. Wine v51 wrote 366 pages.
  A diagnostic Rust bake with relaxed page limits matched all 18 decoded
  entries after reproducing the collapsed shadow on surface 529 at grid
  point 44,479. Production rejects both oversized builds before publication.
  With tracing enabled, production v51 matched all 18 Wine entries
  (`0x92c124ef0283373c`), correcting four grid and 20 lightmap bytes.
  This build used 4,552 switched rectangles across 20 pages.
  Traced v50 also matched all 18 entries (`0x1e8eb6bacadf1fe1`), with
  6,596 rectangles across 36 pages.
  Linux and Windows GNU/Wine archives with tracing matched byte for byte
  for each version. ShineNative loaded both versions and rejected the
  original oversized v51 output with `Lightmap(TooManyAtlases)`.
- [x] Compare duplicate SES script paths with punctuation, accented letters
  and nested directories. Uppercase component ordering raised exact BSP
  matches from 28 to 48 of 50. Both remaining Wine runs ignored both
  Cyrillic scripts. Preserve readable Unicode paths in Rust.
- [x] Follow linked SES files and directories in trusted overlays.
  The EffectLab subset from Water through Gameplay plus pickups lost
  21 texture records and one flare when links were skipped. Linked and
  copied assets now produce identical BSP and fast-VIS/LIGHT archives
  in both formats, and all 3,080 preview mappings match per format.
  Wine matched every v50 entry. Only `SFog` differed in v51: Wine
  wrote two negative side indices in BSP and six in the combined build
  where Rust wrote side 2. ShineNative loaded all four lit archives.
- [x] Verify repeated SES `Sequence` blocks, frame separators and `Map`
  overrides across layers. All 108 finite Wine builds matched after
  correcting first-frame parsing and aborted overrides. Both versions
  retained all 3,080 installed preview mappings byte for byte.
- [x] Classify all 370 approximate projections in the 31 shipped levels.
  Each uses a coordinate omitted by the face's classic MAP basis. None
  matched a nonzero-area planar surface by plane and texture index.
  `shipped_collision_brushes_and_patch_grids` checks the counts; the
  exporter still produces identical MAP bytes on all 31 inputs.
- [x] Check the five omitted collision brushes against v50 rebuilds with
  `--keep-v50-contents`. Each collapses to a line: `Orcstone` 542/543
  and 559/560 span 96 units along local X in models 5 and 6; `Summoning`
  67 spans eight units along world Z. Sample the center and both ends,
  offsetting each coordinate by 0, ±0.125 and ±box radius. Of samples
  inside an omitted brush, all 3,690 boxes (radii 1 and 16) still overlapped
  a solid or window in the rebuilt model. Eight of 21 point samples lost
  coverage: local `(±48 or ±47.875, 99.4107666015625, -240)` in each
  `Orcstone` model. These are stationary plane tests, without movement
  or engine trace tolerances.

- [x] Compare 250 v50 and 95 v51 [matched fixtures](ShineMap-compiler.md#differential-tests)
  under Wine and Rust. Compare every decoded entry and rerun standalone LIGHT.
- [x] Match `-extra` and `-extrawide` on the v51 point-lit room. When
  filling holes, `0043fb10` excludes both high edges of the scratch
  buffer. v50 counts the extra row and column as black neighbors.
- [x] Register parsed patch textures between source brushes (`0042f6a0`),
  including the emissive `fogx` and `fogy` cases. In legacy mode, warn
  and skip unsupported uncapped axial profiles while retaining their
  texture and plane records (`00426b60`). Default builds reject them.
- [x] Reproduce `00432650`'s initial-tree fallback for `openhole` and
  `fulldetail` with v50 `--legacy-bugs` and the corresponding v51
  fallback (`00434ab0`) on open rooms. Keep `-leaktest` and builds
  requesting VIS strict; `-ignoreleak` still uses the separate flood path.
- [x] Read v51 SPRT1 with either boolean hint state. Original standalone
  VIS gave identical visibility with all 96 portals marked across four corridors.
- [x] Rebuild v51 patch lightmap grids for BSP and LIGHT (`004338d0`,
  `0043fb10`). Remove nearly collinear controls, then resample at the
  material spacing. `--legacy-bugs` retains the horizontal test vectors
  and updates the vertical span slot using Z (`004295d3`). All 36 narrow
  patch builds matched Wine. Standalone LIGHT recovered eighteen additional
  Wine grids with unspecified spacing and checks all control UVs before
  accepting a replacement. `0043e160` skips zero-index patches
  during facet construction. `004429f0` skips zero-power flares.
- [x] Rotate v51 windings after T-junction insertion (`0042e790`). Match
  ten join and patch-border cases, including pivots and disabled repair.
- [x] Implement v51 VIS `-merge` and `[VIS] Merge`, including boundary
  checks, hint handling, portal joins and expansion to BSP cluster IDs.
  Match eight corridor visibility results and six community merge counts.
- [x] Implement v51 passage filtering, `-nopassage`, `[VIS] NoPassage`,
  separate directional separator caches and original flood-size tie ordering.
  Match MaxRoom, `ht_dm2` and `ruscus58` with and without merging in
  passage mode after applying the original float stores during clipping.
- [x] Match direct `-merge -nopassage` on the same three maps by checking
  all valid separator vertices during recursive clipping.
- [x] Identify the allocation-dependent `v51fogbox` side index and retain
  the valid forward side. See the [Wine observations](ShineMap-compiler.md#differential-tests).
- [x] Compare decoded BSP, VIS and LIGHT records on the documented
  fixtures, including standalone reruns. The volume comparisons cover
  MaxRoom, `ht_dm2` and six fractional slopes with zero and one bounce.
- [x] Compare all 31 rebuilt levels with the shipped archives in
  `trace_rebuilt_multiplayer_spawns`. Set `SHINEMAP_REBUILT_DIRECTORY`
  to a directory of `<name>-stock.slv` and `<name>.slv` pairs. With
  `--keep-v50-contents` on v50, all 31 object lists and 36,348 retained
  brush contents matched. Unchanged `-onlyobjs` updates reproduced the
  rebuilt files. From 169 Deathmatch and 123 team starts, ShineNative
  cast 1,024-unit traces in six directions with masks 1 and 3. All
  3,504 eight-unit half-extent box traces and 3,500 of 3,504 point
  traces matched solid flags and travel distance within 0.01 units.
  At Z=432 on `konst`, two grazing rays differed for both masks:
  +Y from `(208,1024,432)` and −X from `(-1248,48,432)`. The rebuilt
  tree links brush 342 through an additional leaf without the Z=432
  split on the +Y path. The test records the differing fractions and
  checks agreement one eighth of a unit above and below both rays.
  Running the original v50 compiler on the exported `konst.map` produced
  the same 14 decoded BSP entries as Rust, including the leaf links.
  The discrepancy is between the shipped level and its reconstruction.
- [x] Repeat the grazing rays and `Orcstone` endpoint tests in the
  original dedicated server under Wine. At game time 3.05 s an isolated
  launcher called `ShineEng.dll` `TraceWorldAndObjectSweep` (`1012a9b0`)
  on the loaded model's headnode. Compare solid flags and travel distance
  within 0.01 units for masks 1 and 3, with point and symmetric box
  half-extents 1, 8 and 16. These are model-local collision tests;
  they exclude linked entities and player movement logic.
  - `konst`: all 48 sweeps agreed with shipped, including Z offsets
    of ±0.125. At Z=432 both point fractions were identical across
    shipped and rebuilt levels (`0.09885302` and `1` for either mask).
    Maximum travel difference across all sweeps: 0.000023 units.
  - `Orcstone`: for each of the eight points above, sweep each axis
    in both directions from 32 units before to 32 units beyond, then
    test the two halves separately. Of 288 point sweeps, 112 differed
    in solid flags and another 32 in distance. At local Y=99.4107666015625,
    Z=−240, model 5, X=−80→−16 hit at −48.0125 shipped and −32.0125
    rebuilt. All 864 box sweeps agreed within 0.000733 units.
  - Across all 1,200 sweeps, Rust and stock v50 builds of the same
    recovered MAPs matched every result word except a process pointer.
- [x] Re-export both rebuilt SLVs and compile the MAPs again. With
  `--keep-v50-contents` both `SBrushes` entries stayed byte-identical.
  All 7,422 exported faces retained the same per-brush multiset of
  material names and U/V offsets. `Orcstone` retained all 1,616 leaf
  brush links; `konst` changed from 1,389 to 1,374. Both compilers
  produced identical links on the second export. Of 28 decoded BSP
  entries, only `Orcstone` `STexInfo` differed (seven unused bytes on
  `LampFlareN90`). `reexport_grazing_collision_maps` pins both hashes.
  Repeating all 1,200 engine sweeps on the second builds matched between
  compilers except for pointers. Relative to the first builds, solid
  flags stayed identical and travel changed by less than 0.001 units.
- [x] Apply `--restore-inline-collision` to the first and second v50
  `Orcstone` BSPs and first-generation `+bsp +vis -fast +light` from
  each compiler. Brushes 542/543 and 559/560 return to their original
  slots, bringing the totals to 572 brushes and 1,620 leaf references.
  The original engine matched all 288 point and 864 box sweeps per
  archive against shipped within 0.01 units (6,912 comparisons).
  Each compiler pair agreed exactly except for process pointers in
  trace results. First-generation restored BSPs matched all 14 decoded
  entries. The second BSP pair and lit pair each differed by seven
  pre-existing unused `LampFlareN90` texture bytes. ShineNative loaded
  both lit archives before and after restoration. Visibility, draw
  surfaces, objects and lighting stayed byte-identical to each input.
- [x] In shipped v50 `Summoning`, `LavaRed04` brush 67 is a line at
  (1984,1472) from Z=−896 to −888, with contents `0x18000002`.
  Leaf 592 references `[69,67,66]`. Replacing only the middle reference
  with a duplicate of 69 reproduced every non-pointer trace word of the
  unmodified Rust and original-compiler reconstructions. Mask 2 changed
  509 distances (up to 68.077 units), mask 3 changed 243 hit contents
  at equal distances, and mask 1 stayed identical.
  - Sweep the center and both endpoints with independent 0 and ±0.125
    offsets on all axes. Use both directions along X, Y, Z and both XY
    diagonals, ±32 per moving axis, full and half segments, masks 1/2/3,
    and symmetric half-extents 0/1/8/16. The same dedicated-server hook
    at `1012a9b0` recorded all 22,680 results per archive.
  - Match leaf bounds, contents and ordered neighbors. Restore the link
    in leaf 586 (default v50) or 592 (`--keep-v50-contents`), renumber
    later brushes including five `SFog` links and preserve brush 65's
    compiled contents. Each of the three BSPs and three fast-VIS lit
    builds (both Rust modes and Wine) matched every non-pointer result
    word against shipped after restoration. ShineNative loaded all three
    lit builds before and after. `restore_summoning_world_window` pins
    both Rust BSPs; `world_link_matches_geometry_and_preserves_order`
    exercises changed, duplicate and ambiguous links.
- [x] Load 58 pairs of Rust and original-compiler BSPs in ShineNative
  from the same 29 reconstructed sources under v50 and v51. The object
  lists matched. All 13,008 world brush traces from multiplayer starts
  matched solid flags and travel distance within 0.01 units, including
  the grazing `konst` rays in both versions.
- [x] Compare all 848 decoded BSP entries from those 58 builds. Every entry
  matched on 20/29 v50 and 24/29 v51 maps. The residuals total 512 unused
  lightmap UV bytes, 59 v50 effect texture bytes and two invalid v51 fog
  indices (`Refinery`, `esut`). All 58 portal files matched including CRLF,
  and all 58 unchanged full-source `-onlyobjs` updates preserved their SLVs.
- [x] Carry initialized T-junction scratch slots across inline models.
  `Requiem` now matches every Wine entry in both versions, eliminating
  54 differing bytes each. Fourteen smaller room builds with one to
  three recovered models matched Wine, including all ten that previously
  differed. The other 56 reconstructed BSP hashes stayed unchanged.
- [x] Repeat `rng`, `run_ctf` and `Summoning` in both versions, twice
  unchanged and with one- and 92-character `worldspawn` test values.
  All six same-input pairs had identical vertex bytes within the fresh
  staging directory. Eleven of twelve metadata-only changes also altered
  20–39 bytes of unused unlit UVs in Wine. Rust changed only `SObjects`
  in all twelve builds. Keep deterministic zeros for unwritten slots.
- [x] Automate all 58 builds in `recovered_v50_sources_both_compilers`.
  The [fixture](../shinemap/tests/fixtures/recovered-bsp.txt) lists the
  shipped filename, then the decoded BSP and CRLF portal FNV-1a hashes
  for v50 followed by v51. The BSP references use Wine output with
  deterministic Rust values substituted only for the exceptions below.
  The test hashes every output byte in the decoded entries, verifies the
  portal text and requires byte-identical object updates. Run with
  `SHINE_TEST_DATA_DIRECTORY="$PWD/../NMG/HTT/Data" cargo test --release -p shinemap --test parity -- --ignored --exact recovered_v50_sources_both_compilers`.

| Field | v50 exceptions | v51 exceptions |
|---|---|---|
| `SVertexes` lightmap UVs on unlit faces | `Summoning` 74 bytes, `rng` and `run_ctf` 89 each | `Summoning` 72 bytes, `rng` and `run_ctf` 94 each |
| `STexInfo` effect fields | `Cross`, `Guards`, `Orcstone`, `af`, `prayer`, `towers`, `Summoning` | None |
| `SFog` side index | None | `Refinery` and `esut`, four bytes each |
