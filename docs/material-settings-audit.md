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
the flag. The other 59 require separate handling. `surface_detail_texture`
suppresses detail on all 41 `NoDetail` definitions. These are parser and
selection checks; they cannot verify final GPU state.

Five of 2,416 literal map/type pairs have conflicting requests:

| Map | Default example | NoMipmaps example |
|---|---|---|
| env/chrome | EnvN03, CTF_BlueFlag | PistolCover, ShotgunEnv, HyperBlasterEnv, RLauncherEnv, Desk_ModEf |
| blood/blood_3 | BloodMark2 | BloodTrail0 |
| lens/1 | LensFlareN01 | CisternSnow |
| t99/cloud_up | ConsoleBackground | DayBlue, Desktop |
| t99/sky50_dn | ConsoleBackground | Desktop |

## Findings

- Original OpenGL: `2003ced0` requests flags 3 for `EF_NO_MIPMAPS`.
  Name lookup at `2007d230` distinguishes texture variant but does not
  receive sampler flags. `2007e450` returns an existing active entry before
  assigning new flags. Thus same-name, same-variant loads can inherit the
  first request. Actual load order and resulting GL state remain unmeasured.
- ShineNative: `map_view/loader.rs` separates view weapon chrome using
  `env/chrome:nomips` (91d531f8). Most other cache entries use the path
  alone. `map_view/sim.rs::set_texture_filter_options` applies the exception
  per texture ID, so a shared ID cannot honor opposite requests. The exception
  controls filtering; `sdl3_window/gl_textures.rs` can still build mip levels.
- The muzzle flash loader reads the blend from `flash_material` but never
  registers the texture's mipmap exception. PistolFlash, RifleFlash,
  MachineGunFlash, ShotgunFlash, RLauncherFlash, PulserFlash and
  HyperBlasterFlash request it. Other loaders may already have registered
  an ID. World sequences, overlays and extra layers also lack the base
  texture's explicit registration. `ExpN01` combines NoMipmaps and Sequence.
- `ParsedUiLayer` consumes `ClampTexCoords` without storing it. WakeMark
  requests it on both splash layers. A separate draw path could still clamp.
- The generic `wall_effect_spec` consumes `DepthMask`, `DepthFunc`,
  `AlphaFunc`, `BumpDetect` and `TexColorOp` without retaining their values.
  The specialized cutout parser recognizes 73 of 84 AlphaFunc definitions.
  Check the other 11 (including Leaf, LeafN01 and FlagBlueCTF) before
  assuming cutout coverage. Generic parser acceptance alone does not tell
  which specialized path was selected.

This audit covers static declarations and selected application paths. It
does not validate every blend, cull, sort, texture transform, procedural
effect or draw, or the Direct3D backend. For runtime verification, compare
the bound texture ID, minification filter, wrap and depth/alpha state at
each draw with the active layer and repeat with reversed load order.
