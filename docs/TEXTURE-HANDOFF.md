# Enter texture rendering handoff

## Goal and constraints

Continue implementing missing **Enter level texture/effect rendering** in
`ShineNative`, incrementally and without degrading the working view. The user
has been testing the results and asked to preserve this context for a new
session. Read `AGENTS.md` first: it governs builds, commits, Ghidra identity
verification, manifests, and protecting the original installation.

The Git repository is `shine-rust/`; the workspace root is its parent.
Extracted test data is `../NMG/HTT/Data/`, with case-sensitive paths such as
`Maps/enter.SLV`. Test executable launches using a separate staged copy, not
the original installation. `progress/opengl.json` records renderer
implementation and verification status; do not treat preview code as a full
RendOGL port.

## Important regression: do not normalize native world UVs blindly

An uncommitted experiment changed `ShineNative` to divide planar and patch
surface texture coordinates by the loaded image dimensions using
`slv_geometry::base_texture_uv`. The user reported that it made almost
everything render oddly and caused lag. That entire experiment was removed,
and `ShineNative` was rebuilt. The user then confirmed **both problems were
gone**. Do not reapply this change just because the bridge uses that helper.
The relationship between on-disk vertices, bridge preprocessing, native data,
and the original renderer's UV normalization needs targeted investigation and
visual/runtime evidence before any further change. Unit tests of the arithmetic
alone did not catch the regression.

The user's confirmation was after the rollback and before the later
`048bd4f` lava change; it is not visual verification of that lava change.

## Current implementation

The following incremental commits are in the current history:

| Commit | Change | Important limitation |
| --- | --- | --- |
| `c20e0e7` | Recognized lightmapped numbered wall sequences advance in native opaque pass. | Timing is an approximate scene clock. |
| `4952a95` | Sort translucent/additive surfaces back-to-front by transformed surface center in eye space. | Intersections and large surfaces can still blend incorrectly. |
| `4f4da23` | Recognized environment overlays, including chrome and LightingN04, draw over opaque surfaces with camera-dependent UVs. | UV formula and LightingN04 turbulence are approximations; appearance and original timing are unverified. |
| `e5be80e` | Distinguish `ONE ONE` and `SRC_ALPHA ONE` additive blends. | Generic script fallback remains approximate. |
| `b1ced9f` | Recognized opaque `NoLightmap` scripts skip the lightmap pass. | Unknown fallback scripts retain previous behavior. |
| `f084e94` | If an animation's first frame is missing, use the first available frame as a fallback. | Not a general animation evaluator. |
| `048bd4f` | Exact recognized `LavaRed01` preview uses its orange tint and source texture alpha. | Palette procedure, turbulence and stretch are not implemented; not visually verified. |

Primary files:

- `src/frontend/map_view.rs`: native map loading, material classification,
  texture upload cache, animation, opaque/lightmap/environment/translucent
  passes, `lava_wall_preview`, and asset-backed tests.
- `src/frontend/sdl3_window.rs`: native texture upload and map launch.
- `src/renderer/formats/resource.rs`: bounded effector/material parsers and
  texture archive support.
- `src/renderer/formats/slv_geometry.rs`: SLV mesh extraction and environment
  UV / LightingN04 turbulence approximations. The UV regression warning above
  applies to `base_texture_uv`.
- `src/renderer/formats/effector.rs`: effector script index and tokenizer.
- `src/renderer/fire.rs`: `Hell05_purple` procedural preview and its tests.
- `OPENGL-STRUCT-RE.md`, `README.md`, `TODO_AI.md`, and
  `progress/opengl.json`: existing findings and limitations. Ghidra is the
  canonical source for new reverse-engineering annotations.

## Unimplemented Enter material candidates

An exploratory, read-only scan of Enter's SLV texture-info names against
`EffectorScriptIndex` found these material scripts still falling through the
generic preview or otherwise not fully implemented. This is a list of
**candidates**, not proof every material is visible in the current viewpoint:

- `tesla0`: Enter's purple-floor corridor ceiling uses this yellow lightning
  material. A script-gated native preview renders its two shipped additive
  electric textures with approximate brightness waves, turbulence, scroll and
  rotation. Its script's environment-mapped lightmap modulation layer is
  also rendered; environment coordinates are approximate. Modifier ordering,
  wave phase, original clock and visual equivalence remain unverified.
  The user reported a grainy ceiling background in
  `screenshots/Enter_YellowCeiling_Native.jpg`; the missing modulation was
  identified as a possible cause, but this change needs visual confirmation.
- `Tesla4`: multiple additive electric layers with waveform color,
  scale/turbulence/scroll/rotation and a grid layer remain unsupported.
- `LightingN10`: four additive environment layers with rotations.
- `LightingN11`: procedural/deformed base and additive environment overlay.
- `MonitorN01`: `monitornoise` procedural texture.
- `Hell05_purple`: a script-gated 25 Hz procedural preview now exists, using
  the shipped palette and 65 Blaze emitters. Particle motion and the directional
  filter now follow recovered original paths. A private instance of the
  original random algorithm uses a guessed initial seed; the DLL shares its
  state with other procedures. User testing identified unwanted directional
  drift in the prior type-5 implementation; this pass corrected the dispatch to
  Blaze type 4, with randomized movement on both axes. The user supplied
  `screenshots/Enter_PurpleFloor_OG.jpg` as a reference; visual equivalence
  of the updated preview has not yet been checked.
- `FireCtfBlueN01`: the blue wall panels near the purple floor use
  `Sparks::ctf_base`. The native preview now loads its blue palette and
  Gametes emitters and animates the texture at approximately 25 Hz. Its
  particle simulation, random stream and timing remain approximate; compare
  against the original reference in `screenshots/Enter_BlueWall_OG.jpg`.
- `Hell11`, `Hell13`: procedural fire effects; generic image
  fallback does not implement their procedures.
- `LavaRed01`: the native preview now includes approximate animated UVs and a
  30 Hz procedural texture based on the shipped lava drop locations. The radial
  distortion is not the original water simulation and is not visually verified.
  Other lava materials and general water procedures remain unsupported.
- `FogN52`: Enter's fan shaft is a white fog brush (bounds from `SFog`,
  `SBrushes`, `SBrushSides`, and `SPlanes`). The native preview overlays its
  assigned static opaque geometry with an approximate ray/plane fog distance.
  The plane avoids view-dependent disappearance caused by clipping rays to
  the brush's side faces; this adjustment still needs visual confirmation.
  Original projected fog coordinates, moving models, transparent geometry,
  and visual equivalence remain unverified. `FogN02` and animated fog
  parameters remain unsupported.
- `MirrorN03`: glass fallback only, **not reflected-scene rendering**.

Prioritize one bounded effect at a time. Parse exact supported script shapes,
reject unknown modifiers rather than silently pretending to implement them,
and separate static evidence, approximation, and visual observations. Existing
`renderer/fire.rs` implements a different Desk logo fire preview and should not
be assumed to match these procedures. Effects can be expensive: avoid large
per-frame allocations, unnecessary texture reuploads, and changing all
materials to implement one.

### Purple effect investigation

The open Ghidra programs' executable paths and recorded SHA-256 values were
checked against the `AGENTS.md` baselines on this pass; the on-disk files also
matched. In `RendOGL.dll`, `SparksProcedureUpdateFrame` (`0x2000ae30`) calls
`UpdateSparkRecordsAndPixels` (`0x20008290`), then one of two patched filter
variants and `UpdateSparkType22PixelOverrides` (`0x2000adb0`). The filter
wrappers patch operands in writable code and call it in multiple passes. The
variant A's interior uses current[x-1], current[x], current[x+1], and next[x],
overwriting rows in order and preserving the original first row for the final
row. The heat lookup built at `0x20007d30` applies the configured heat (149).
The native preview implements this directional filter and Blaze type
4/0x20 motion. The previous identification of Blaze as type 5/0x21 was wrong:
the name table at `0x2009ceb8` maps `Blaze` at `0x2009d244` to 4, while type 5
points to `OzHasSpoken`. Type 4 spawns 0x20 particles with independent random
signed X and Y velocities; they subtract 5 heat and disappear on underflow.
The original crosses row boundaries for the first column; on
the last row the byte before the saved first row is the high byte of the
zero-extended first-pixel temporary and is zero. `NextProcedureRandomWord`
(`0x2000c0a0`) uses a shared lagged XOR table initialized from C `rand` bytes.
The preview uses a private default-seeded MSVCRT sequence, not the unknown
process-wide state. Expired records are replaced by the last record and skipped
for the rest of that update. The 25 Hz scheduler runs at most one update per
call and caps the remaining delay at one interval. Ghidra now has an
`OGLBlazeParticle` variant struct describing the type 0x20 record and a
separate `OGLSparkType21Particle`. The previous incorrect type-21 name and
description were corrected.
These are static observations, not an in-game comparison. Initial source
pixels, shared random seeding/consumption, texture upload and exact runtime
timing remain unverified. Compare the updated preview to the supplied
  screenshot and, ideally, an original animation. The user subsequently
  confirmed the purple floor and blue wall effects look good.

## Verification and workflow

As of `048bd4f`, the following commands succeeded from `shine-rust/`:

```sh
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib
cargo test --test native_launch
python3 scripts/test-progress-report.py
cargo build --release --bin ShineNative
cargo build --release --bin Shine --target i686-pc-windows-gnu
cargo build --release --bin ShineNative --target x86_64-pc-windows-gnu
```

The library run reported 265 passing tests; native launch reported one passing
test; the progress script reported 11 passing tests. These do not prove visual
correctness or original-renderer equivalence. The build emits existing Rust
2024 unsafe-operation warnings. The user previously tested the rollback, but
no visual test of the later lava preview is recorded.

Always build after changes and commit milestones per `Agents.md`. The global
`commit.gpgsign` was set to `false` after the configured signing key was
unavailable, as that guide instructs. Before new work, inspect `git status`
and preserve any new user changes. If a render change visibly regresses the
game, isolate or remove only the change you made and rebuild; ask the user to
retest rather than claiming success from nonvisual tests.
