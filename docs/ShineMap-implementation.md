# ShineMap Rust implementation checklist

Goal: compile TrenchBroom-authored levels into v50 SLVs playable in the
original game and ShineNative. See the [compiler research](ShineMap-compiler.md),
[SLV records](file-formats/SLV.md) and [guide audit](ShineMap-audit.md).
Check items for the specific capability tested. Track original-game comparisons
separately. Live `/ShineMap.exe` in Ghidra is authoritative for static analysis;
the CSV exports can lag ongoing edits. Recheck uncertain fields before use.

## 1. Compiler foundation and object-only updates

- [x] Standalone Cargo package, CLI tests and CI builds for Windows, Linux and macOS.
- [x] Preview selected BSP → VIS → LIGHT passes with `--dry-run`.
- [ ] Complete per-stage switches, values, defaults and error diagnostics.
- [ ] Resolve `shinemap.ini`, input paths, data directories, cache, logs and outputs.
- [x] Tokenize map source with line tracking, quoted strings, comments and lookahead.
- [ ] Support bounded `$include` expansion and report include chains.
- [x] Read entities, ordered key/value pairs and classic brush faces with texture parameters.
- [x] Read `patchDef2` dimensions, control points and UVs in compiler order.
- [x] Check syntax with `ShineMap --check shinemap/tests/fixtures/brush.map`.
  The [parser tests](../shinemap/tests/map.rs) exercise synthetic inputs;
  original compiler and TrenchBroom round trips remain open.
- [ ] Resolve effector/material defaults and face overrides; load textures and SMD
  models. Evaluate sharing portable archive and format code with ShineNative.
- [x] Read and write v50 SPCK collision archives, checking each decoded payload
  before output. Test compression, bounds and version checks.
- [ ] Extend the writer to VIS and LIGHT payloads. Keep v51 separate.
- [x] Assign inline model keys and switched light styles; serialize `SObjects`
  for ordinary source entities. Special brush transformations remain open.
- [x] Export editable entity source and implement standalone `+bsp -onlyobjs`
  on a fresh output path. Check inline model indices, counts and classes.
  [Round-trip tests](../shinemap/tests/slv.rs) compare original object text
  and verify untouched payloads after an edit.
- [x] Derive integer pivots from explicit origin brushes and reject changes
  to inline model origin strings in object-only updates.
- [ ] Detect changes to brush shapes, same-class inline model ordering and
  baked light bindings. Validate edited levels in both games;
  ShineNative's offline `PreparedLevel` reader accepted 29 edited v50 copies.

## 2. First playable room

- [x] Build local planes and windings; clip convex brushes and reject degenerate,
  duplicate and mirrored sides. Test axial and distance snapping thresholds.
- [x] Compute bounds, area, volume and six ordered axial collision sides.
- [x] Intern paired planes across brushes and encode 20-byte `SPlanes` records.
  Adjacent cube tests check shared boundary indices and axial pair order.
- [ ] Compare plane ordering and snapping thresholds against original compiler output.
- [x] Build the first world BSP, split structural brushes and classify opaque
  leaves using explicit flags. [Tests](../shinemap/tests/bsp.rs) sample a
  six-wall room, overlapping solids, a slope and a two-axis grid cut.
- [ ] Compare first-pass trees with the original after material resolution,
  including thin fragments and mixed contents.
- [x] Emit collision brushes, axial bevels, brush sides, nodes, leaves, leaf
  references and the world model to a [collision-only SLV](ShineMap-compiler.md#exporting-world-collision).
  [Offline traces](../tests/shinemap_collision.rs) hit all six room boundaries.
- [x] Generate planar faces, texture projections, vertices, indices and model surface spans.
- [x] Write a [minimal SLV](ShineMap-compiler.md#compiling-a-textured-room) with worldspawn
  and a player spawn. Render the room in both ShineNative OpenGL backends.
- [ ] Load the sealed
  room in both engines and walk against each wall, floor and ceiling.

## 3. Complete BSP

- [x] Generate first-pass portals, flood from entities, fill unoccupied leaves
  and diagnose leaks with optional `.lin` output. [Tests](../shinemap/tests/bsp.rs)
  cover a sealed room, missing ceiling, player clip and absent seeds.
- [x] Clip sides into the filled tree, merge visible fragments and rebuild the
  BSP and portals. Number clusters, flood areas and insert detail brushes.
- [ ] Compare portal geometry, cluster order and leak paths with the original compiler.
- [ ] Handle detail, origin, area portals, fog volumes, sky, clip, ladder and
  other brush and face flags from the guide.
- [ ] Build curved brushes, Bézier patches, embedded map models and inline
  brush models. Test a rotating object and a moving door.
- [ ] Merge, subdivide and weld surfaces; repair T-junctions and compare
  equal-score splits, bounds and edge continuity.
- [x] Emit `.spt` portal data for sealed brush worlds with `--export-portals`.
- [ ] Validate compiler diagnostics and logs.

## 4. VIS

- [ ] Load SLV and SPT independently; validate clusters and directed portals.
- [ ] Implement fast visibility, full portal flow and sorting controls.
- [ ] Compute visibility and hearability sets, compress rows and update
  `SVisibility`. Compare decoded rows across a U-shaped corridor and a door.

## 5. LIGHT

- [ ] Build trace geometry, inline origins and material-aware occlusion.
- [ ] Implement point, spot, area and sun/sky sources; verify attenuation,
  shadowing, transmitted light and reflected-light behavior.
- [ ] Sample surfaces and curves, including enhanced sampling and edge filtering.
- [ ] Pack lightmap pages and style spans; test page rollover and switched lights.
- [ ] Bake grid samples and verify the resulting lighting lumps in both engines.
- [ ] Establish a single-worker baseline before parallelizing VIS/LIGHT;
  compare deterministic output across worker counts and check rounding differences.

## 6. TrenchBroom integration (can overlap milestone 2)

- [ ] Verify the exported `.map` dialect with a checked-in minimal room.
- [ ] Supply game configuration and entity definitions (`.fgd`) with keys,
  defaults, spawn flags, targets and model previews where available.
- [ ] Expose textures, effector previews and brush/surface flags; verify a
  save/reopen round trip preserves names, UVs and flags.
- [ ] Configure compile and launch profiles for all three platforms. Exercise
  paths with spaces and surface compiler errors in the editor.

## 7. Differential tests and regression maps

- [ ] In a staged installation, compile identical fixtures with the selected
  original compiler and Rust. Record inputs, settings, versions and diagnostics.
- [ ] Compare decoded BSP, VIS and LIGHT records after each stage, including
  standalone reruns. Explain tolerated numeric differences.
- [ ] Compare collision traces, visibility, lighting and gameplay in both engines.
- [ ] Once SLV output is understood, build the [EffectLab test rooms](ShineMap-audit.md#deferred-effectlabslv-test-map)
  and automate fixed-camera and gameplay regression checks.
