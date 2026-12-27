# Material settings audit

Run from the repository root:

```sh
cargo run -q --example material_audit -- ../NMG/HTT/Data > materials.tsv
```

The example uses ShineNative's script index (first definition wins), reports
parser coverage on stderr and emits a row per effective definition. It counts
keyword presence, not repeated layers. The conflict scan groups literal
`Map =` references by lowercase path and declared `TexType`, excluding `$`
sources. It does not expand sequences, inspect STX flags, resolve aliases,
or determine which materials coexist in a level.

## Installed data

3,170 definitions; 344 contain `NoMipmaps`, including 128 with multiple
literal map assignments. All 285 accepted by `parse_ui_effector_body` retain
the flag. The other 59 are 19 sky effectors and 40 `t12/hole*` cutout grates,
all handled by the map loader. `surface_detail_texture` suppresses detail on
all 41 `NoDetail` definitions.

Five of 2,416 literal map/type pairs have conflicting requests:

| Map | Default example | NoMipmaps example |
|---|---|---|
| env/chrome | EnvN03, CTF_BlueFlag | PistolCover, ShotgunEnv, HyperBlasterEnv, RLauncherEnv, Desk_ModEf |
| blood/blood_3 | BloodMark2 | BloodTrail0 |
| lens/1 | LensFlareN01 | CisternSnow |
| t99/cloud_up | ConsoleBackground | DayBlue, Desktop |
| t99/sky50_dn | ConsoleBackground | Desktop |

## Verified OG `RendOGL.dll` behavior

- `2003ced0` (`EffectorCompileLayer`):
  - `NoMipmaps` (and `EF_NO_MIPMAPS` from `Params`) requests flags `3`
    (`TEX_FLAG_NOMIPMAPS | TEX_FLAG_NEAREST_FILTER`), skipping mip uploads
    and anisotropy in `2007d6a0` and filter updates in `200805e0`.
  - `ClampTexCoords` sets packed state bit `0x2000` (`OGL_STATE_TEXWRAP_CLAMP`),
    applied as `GL_TEXTURE_WRAP_S`/`T` in `20055670`.
  - `DepthMask` sets bit `0x100` when bare or truthy and clears it when falsy;
    `NoDepthTest` clears `0x100` and sets `0x10000`.
  - `AlphaFunc` sets `0x10000000`/`0x20000000`/`0x40000000` (`GT0`/`LT128`/`GE128`);
    `DepthFunc = Equal` sets `0x100000`.
  - `TexType = Bump` (`arg4 == 1`) and `TexType = Environment` (`arg4 == 2`)
    are both rejected when `NV_register_combiners` bump support is unavailable.
- `2003ab10` (`EffectorCompileParams`): `SkyBox` loads faces with flags
  `0x8000b` (no mipmaps, linear, clamp).
- `2003f840` (`LoadNumberedTextureSequence`, call at `0x2003fa7a`): hardcodes
  `flags = 0`, so OG ignores `NoMipmaps` on `ExpN01` (the sole shipped
  `NoMipmaps` + `Sequence` material).
- `2007d230` / `2007e450`: name lookup distinguishes texture variant but does
  not receive sampler flags, and returns an existing active entry before
  assigning new flags. Thus same-name, same-variant loads in OG can inherit
  the first request.
- Breakdown of shipped keywords:
  - All 84 `AlphaFunc` definitions use `GE128`.
  - All 79 `DepthFunc` definitions use `Equal` on cutout `$lightmap` layers.
  - All 120 `BumpDetect` and all 361 `TexColorOp` definitions appear solely
    on `TexType = Bump` / `TexType = Environment` pairs (0 outside bump pairs).
  - The 120 `DepthMask` definitions are 84 cutouts, 13 `NoDepthTest` flares/coronas,
    2 additive wall effectors (`OverFlareN01`, `OverFlareN02`), and 21
    `DepthMask = False` skies/lightning effectors.
  - The sole `ClampTexCoords` definition is `WakeMark` (both splash layers).

## ShineNative bugs found and fixed

- **`NoMipmaps` cache aliasing & missing registrations (bug, fixed):**
  `map_view/loader.rs` now uses a shared `load_cached_tex_mode` helper that keys
  `NoMipmaps` requests separately with `:nomips` across world base/overlay/decal/extra
  layers, particle sprays (`CisternSnow`), `poly_blends`, `break_spray`, pickups,
  torches, `impact_anims`, `blood_overlay`, held/view weapons, muzzle flashes
  (`hands/*.smd` `flash_material` uses `FlashPistol`, `FlashRifle`,
  `LittleFlashGun`, `FlashShotgun`, `FlashRLauncher`, `FlashGlauncher`,
  `FlashHyperblaster`, and `FlashSupersonic`; view-weapon bones use
  `PistolFlash`, `RifleFlash`, `machinegunFlash`, `ShotgunFlash`,
  `RLauncherFlash`, `HyperblasterFlash`, and `FlashGrenadeLauncher`;
  `PulserFlash` is not referenced by shipped SMDs), `load_simple_smd`, and
  `smoke_trail_texture`.
  Numbered `Sequence` frames intentionally stay at `no_mipmaps = false` to match
  OG `0x2003f840` (`ExpN01`). Skybox faces, sky clouds, and sky lightning bolts
  register in `no_mipmaps_textures` when required, and live/reload `sky_tex_opts`
  in `sdl3_window/mod.rs` now set `generate_mipmaps: false`.
  `map_view/sim.rs` registers local player and bot skin textures in
  `no_mipmaps_textures` based on the effective player/team effector and forces
  anisotropy to `1.0` for `is_procedural` (including `no_mipmaps_textures`) in
  `set_texture_filter_options`.
- **`ClampTexCoords` discarded (bug, fixed):**
  `ParsedUiLayer` / `ParsedUiEffector` now retain `clamp_tex_coords` and call
  `UiQuadGl::clamp_tex_coords` during `draw_ui_layer`. `wall_effect_spec` also
  retains `clamp_tex_coords`, and `map_view/render.rs` draws `WakeMark` with both
  layers, `GL_CLAMP_TO_EDGE` wrap (restored to `GL_REPEAT`), `tc_mods`, and
  `rgb_wave` brightness.
- **11 missed `AlphaFunc = GE128` cutouts (bug, fixed):**
  `wall_effect_spec` now retains `alpha_func`, `depth_mask`, and `depth_func`,
  and skips `TexType = Environment` layers alongside `TexType = Bump`.
  `classify_material` maps `WallEffectBlend::Opaque` with
  `WallAlphaFunc::Ge128` to `SurfaceBlend::Cutout`, covering 83 of 84 shipped
  `AlphaFunc` definitions (including `FlagBlueCTF`, `FlagRedCTF`, `FlagLogoCTF`,
  `Leaf`, `LeafN01`, `T28/RAB2B`, and all 5 `Flag*DirtHole_bump`). The remaining
  definition, `T00/PORTAL`, is intentionally omitted by `classify_material` as
  an editor utility texture, while remaining recognized by both
  `cutout_wall_script` and `wall_effect_spec`.
- **`DepthMask` ignored on translucent wall surfaces (bug, fixed):**
  `LoadedSurface` now stores `depth_write` from `wall_effect_spec().depth_mask`,
  and the translucent passes in `map_view/render.rs` and
  `map_view/render_portals.rs` enable `glDepthMask(1)` for surfaces that
  request it (such as `OverFlareN01` and `OverFlareN02`) and restore
  `glDepthMask(0)` afterward.

## Non-issues / OG quirks

- `ExpN01` (`NoMipmaps` + `Sequence`): OG `0x2003f840` hardcodes `flags = 0`,
  so keeping sequence frames mipmapped matches OG.
- `DepthFunc = Equal`: all 79 definitions are on cutout `$lightmap` layers,
  which `ShineNative` already renders with `GL_EQUAL` (or inline lightmap).
- `BumpDetect` / `TexColorOp`: all 120 / 361 occurrences belong exclusively to
  `TexType = Bump` / `TexType = Environment` pairs, which OG rejects without
  `NV_register_combiners` bump support.

This audit covers static declarations and selected application paths. It
does not validate every blend, cull, sort, texture transform, procedural
effect or draw, or the Direct3D backend. For runtime verification, compare
the bound texture ID, minification filter, wrap and depth/alpha state at
each draw with the active layer and repeat with reversed load order.
