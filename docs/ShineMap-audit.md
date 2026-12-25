# ShineMap implementation audit and checklist

Scope: [ShineMap User Guide](ShineMap.md), ShineNative source at `0d3dad2`,
and the local `NMG/HTT/Data` extract. The guide mixes editor instructions,
compiler behavior, game rules and the v1.20 effector language. A difference
from the guide needs comparison with the target game version before changing
behavior. Asset counts can vary between installations.

Checked items describe specific observations or tests. Open items describe
remaining implementation or verification work. **Gap** means a missing or
discarded feature in the inspected path; **verify** means evidence is incomplete
or the guide and code disagree. No original-game visual comparison was run.

## Standard effects: 87 guide rows, 129 distinct names

The [inventory](../src/frontend/map_view/shinemap_audit.rs) reads the
[table](ShineMap.md#standard-effects), folds case, strips `.tga`, expands
`Tesla1 - 4`, and takes 40 `T12/HOLE????` definitions from Vicont's
`Transhole.ses`. It uses the runtime script index and material classifiers.
Run from the repository root with loose scripts and maps:

```sh
export SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data
cargo test --lib shinemap_standard_effects_inventory -- --ignored --nocapture
cargo test --lib
```

| Classification | Names | Also in texture info of ≥1 of 31 SLVs |
|---|---:|---:|
| Wall script accepted by `wall_effect_spec` | 106 | 64 |
| Fog parameters parsed separately | 16 | 7 |
| Editor utility, intentionally hidden | 3 | 3 |
| No matching definition in the index | 4 | 0 |
| Total | 129 | 74 |

The earlier generic count of 109 includes `T00/CLGAUGE`, `T00/CLIP` and
`T00/PORTAL`. The loader suppresses these before drawing. Texture info can
contain unused entries and misses indirect references. The inventory reports
each name, classification with zero flags, deformation presence, suspicious
alpha tests, map names, eight sky examples and entity counts. It also checks
opaque GE128 cases on actual surfaces with their stored flags. A successful
run means the scan completed; review the output for changes.

### Effects checklist

- [x] `OverFlareN01`: six `lens/shine4`–`shine9` frames at 0.05 s each,
  additive blue tint, no lightmap. `cross_jump_pads_load_over_flare_n01_additive_blue_stars`
  checks three loaded pads. `Summoning` also references the name.
- [x] `Flag{Pink,Purple,Blue,Green,Yellow}` with clean, `Dirt` and `DirtHole`
  variants all produce deformation data. `FlagPinkDirtHole` resolves to
  `T13/FLAG01VA` with a lightmap. The shipped deformation test also covers
  its `_bump` script; `_bump` variants are outside the table count.
- [ ] **Gap, first priority:** retain `AlphaFunc = GE128` on moving flags.
  All five `DirtHole` variants classify as opaque; all 40 static `T12/HOLE`
  controls classify as cutouts. `cutout_wall_script` requires a narrow script
  layout; the generic parser consumes the alpha test without storing it.
  Add a regression covering alpha 127/128, motion, two-sided culling and
  lightmapping together. Compare both rendering backends at two times.

  | Opaque GE128 surfaces | Maps with matching surfaces |
  |---|---|
  | `FlagPinkDirtHole` | Guards, Locust, af, scf |
  | `FlagBlueDirtHole` | Guards, Locust, af, prayer, scf |
  | `FlagPurpleDirtHole` | Requiem |
  | `FlagYellowDirtHole` | Cross |
  | `FlagGreenDirtHole` | None found; use a fixture |

- [ ] **Verify assets:** locate `OverFlareN03`, `OverFlareN04`, `ArowN01`,
  `Nomark01` in other data versions or document obsolete names. `JumpArowN01`
  is a separate entry. No evidence yet supports aliasing them.
- [ ] **Verify motion:** compare `MorphN01–07`, `ScrollN01–04`, `JumpArowN01–04`
  and `FA01N01–06` at frame boundaries. Start with `Refinery` for Morph and FA01.
- [ ] **Verify compositing:** check `EnvN01–05`, `MirrorN01–03`, `TLN01–05`,
  `TLN07–08`, `FlowN01–02`, `LightingN01` and `OverFlareN02` with portals
  and lightmaps toggled. Flow uses a vertex-fade preview.
- [ ] **Verify procedures:** compare `PoolN01`, `Tesla1–4`, `TeslaN01`,
  red/blue `BaseN01` and `CTFFlagN01` over time. Check `Tesla4`'s opaque
  classification against its layers before drawing conclusions.
- [ ] **Verify fog:** `FogN01–13` and `FogN50–52` parse. Compare inside,
  outside and crossing a boundary, including `FogN02` and `FogN52` in `enter`.

## World, textures and flags

Sources: [SLV geometry](../src/renderer/formats/slv_geometry.rs),
[collision](../src/renderer/formats/slv.rs), [map loader](../src/frontend/map_view/loader.rs),
[materials](../src/frontend/map_view/loader_materials.rs),
[player loop](../src/frontend/sdl3_window/player_loop.rs) and
[map tests](../src/frontend/map_view/tests.rs).

- [x] Read compiled brush collision, leaf visibility, inline models and
  surface meshes. Adaptive Bézier patch subdivision and LOD have tests.
  `r_showlines` has console and renderer paths.
- [x] Resolve direct textures and scripted materials; suppress `Nodraw` and
  utility surfaces. `skips_nodraw_clgauge_and_resolves_scripted_textures`
  covers this distinction.
- [ ] **Verify** loose custom TGA/JPG precedence against STX, DDS mip chains,
  default unassigned textures and model surface overrides. Exercise mixed case.
- [ ] **Verify** `Water` swimming/drowning and `Ladder` climbing for players
  and bots. Player checks exist. Test `Mist` pass-through, `PlayerClip` with
  players versus projectiles, and `Trans` with glass, water and fog.
- [x] Area portal connectivity has a reference-count test; `enter` tests
  mirror visibility. `Cross` exercises rotating doors.
- [ ] **Verify** authored `Area portal` target links through a door cycle,
  `Origin` pivots, `Mirror` reflection with camera clipping, `CullTwosided`
  from both sides, and `Sky` projectile disappearance.
- [x] All eight guide skies parse: `InfRedGalLi`, `EveYellowGal`, `InfRed`,
  `NightBlueGal`, `NightBlueLi`, `NightStar`, `StormBlueLi`, `DayBlue`.
- [ ] **Verify** `NightStar` top-only rendering, lightning timing and the
  `Mist`/`myst` spelling in the guide's fog example. Compiler-only flags below.

## Lighting, sound and objects

Sources: [entity parsing](../src/frontend/map_view/loader_entities.rs),
[loader](../src/frontend/map_view/loader.rs), [simulation](../src/frontend/map_view/sim.rs)
and [pickup table](../src/frontend/map_view/loader_materials.rs). Counts below
are parsed `SObjects` instances, regardless of whether a handler runs.

- [x] Lightmaps and switched styles: `enter_breakable_lights_composite_lightmap_styles`
  and `breakable_light_toggles_targeted_lightstyle_on_destruction` exercise both.
- [ ] **Verify** `target_speaker` (298): noise paths, looping, trigger starts
  and attenuation. Compare volume 0, 1 and 10: the loader resets nonpositive
  values to 1, divides values above 1 by 256, then halves the result.
- [x] Deathmatch/start and team spawn arrays, red/blue CTF flag entities and
  teleport destination lookup exist. CTF tests cover team spawns and flag
  visuals; `enter` exercises teleports.
- [ ] **Verify** `info_player_intermission` (47): demonstrate end-of-match
  camera selection and aim at the named target. Spawn lookup alone is insufficient.
- [x] Pickup table maps small/normal/large/mega health to 10/25/50/100,
  combat/body armor to 50/100 and Fatality, Protector and Boomerang to power-ups.
- [ ] **Verify** Tactical mega-health conversion. `sim.rs` gates health by
  `tct_healthitem_in_tactical` and handles `Medipack` separately. Compare the
  same spawn in Arcade and Tactical.
- [ ] **Verify** weapon exceptions: the table accepts `weapon_pistol` and
  `weapon_machinegun`; the guide excludes pistol and spells `weapon_mashinegun`.
  Investigate two `weapon_pulser` and two `ammo_electra` records without
  matching pickup-table entries.
- [x] Door/lift travel including angles −1/−2, rotating brushes and buttons
  have code paths. Tests exercise moving solid doors in `enter`, the `blade`
  button and `Cross` rotating doors.
- [ ] **Verify** `func_breakable` (94): explicit positive respawn restores
  solidity, but omitted `Respawntime` defaults to zero (disabled) versus five
  seconds in the guide. Test missing, zero and positive values separately.
  The reset loop restores health without an occupant check; verify telefrag
  and kill credit with a player standing inside.
- [ ] **Verify** `trigger_hurt` (116): signed damage supports healing. The
  parser sets 0.1 s intervals or 1 s with flag `0x10`. Test sustained contact
  versus re-entry, `slow`, `silent`, start-off and toggling.
- [ ] **Verify** `trigger_multiple` (37) and `trigger_once`: check `message`,
  cooldown, restart, linked-only activation and `target`/`targetname` chains.
  Use a synthetic once fixture; no exact `trigger_once` class appeared.
- [ ] **Verify** `trigger_push` with `mangle` and `speed` independently of
  `trigger_jumppad` (47). Only the latter appeared in these maps.
- [x] `parse_client_effect_sprays` reads `clefname`, origin and yaw for
  `client_effect` (157) and `map_effect` (135). The guide warns about its
  `clietneffect` typo. Teleporter effects have a dedicated path.

## Effector language v1.20

Sources: [tokenizer and index](../src/renderer/formats/effector.rs),
[layer and sprite parsers](../src/renderer/formats/resource.rs),
[surface rendering](../src/frontend/map_view/render_surfaces.rs),
[sky](../src/frontend/map_view/sky.rs), [fog](../src/frontend/map_view/types.rs),
[particles](../src/frontend/map_view/particles.rs) and [SES notes](file-formats/SES.md).

### Syntax and Params

- [x] Tokenize quoted names, parentheses/braces, `;`, `//` and block comments.
  Index `.Effector` bodies case-insensitively.
- [ ] **Verify** `.StartScript`/`.EndScript` enforcement, duplicate definitions,
  invalid blocks and shared behavior across PolyMesh, CurveMesh, ModelMesh,
  TriMesh and ClientEffect. The index searches tokens for definitions.
- [x] `DeformVertexes` supports Wave, Squeeze and Bulge displacement paths
  with divisor, level, amplitude, phase and frequency.
- [ ] **Gap:** `wave_deformed_position_scaled` evaluates sine. Test Square,
  Triangle, SawTooth, InverseSawTooth and Noise separately from color waves.
  No `NoDeformEdges` or script-driven `TessSize` implementation located.
  Determine which stage subdivides before adding runtime tessellation.
- [ ] **Verify** `Cull` aliases, `Sort` buckets and `SortValue`, `NoSpots`,
  `PolygonOffset`, `NoMipmaps`, `Detail`/default/`NoDetail` on combined layers.
  The loader already checks mipmap and detail settings.
- [ ] **Verify** `Portal`, `FogOnly`, `FogParms` color/density/axis, `FogGen`,
  `SkyBox` faces, `SkyTessPoint`, border, smoothing mask/zones, gradients,
  cloud speed/depth/size and `Lightning`. No dedicated sky smoothing controls
  located in `sky.rs`.
- [ ] **Verify** `BumpEval` Shine/Eye/Wave, scale and offset against moving
  lights. Check `Material` and default selection with the system table below.
- [x] Surface flare tests cover Offset, Identity, LightStyle and emission type.
- [ ] **Verify** Poly average, Fixed, ColorScale, nearby switched lights and
  attached animated coronas through occlusion and destruction.

### Layers

- [x] Map and lightmap lookup, sequence pattern expansion, time stepping and
  wrapping have exercised paths. `TexCoordMod` represents Scale, Scroll,
  Rotate, Stretch, Transform and Turbulence.
- [ ] **Verify** `Random` and non-looping sequences, missing frames, procedure
  binding per layer and modifier order. The generic parser skips `Procedure`
  values; separate loaders bind selected procedures.
- [ ] **Gap:** preserve arbitrary `Blend` factors, `NoPortalBlend`,
  `DepthMask`, `DepthFunc` (LEqual/Equal), `AlphaFunc` (GT0/LT128/GE128),
  `NoDepthTest` and `ClampTexCoords` per wall layer. The generic wall data
  loses explicit state; specialized cutout and sprite paths handle subsets.
- [ ] **Verify** `RgbGen`/`AlphaGen`: Identity, Fixed, Wave, Object/client
  colors and inverses, ObjectLightStyle, diffuse and specular combinations.
  `ShaderColorMode` has vertex/entity and diffuse modes but no distinct
  diffuse-specular mode. Test actual color sources per mesh class.
- [ ] **Verify** `TexGen` Base/Texture, Environment, SphereMap,
  SphereMapEnvironment and LightMap coordinates. Check `TexType` and each
  `BumpDetect` channel; `wall_effect_spec` discards `BumpDetect` and
  `TexColorOp` values even though specialized bump handling exists.

### Client and system effectors

- [x] PolyBlend/AnimPolyBlend and Orients have parsers. ParticleSpray accepts
  Points, Lines, Polygons and PolySegs. Tests cover segment history, one-shot
  budgets, rotated start variation and collision sparks.
- [ ] **Verify** sprite Scale, Trace and zero-vector versus fixed Orient;
  compare particle totals, emits, lifetime, yaw/pitch/speed, force, size,
  color and variation ranges, segment overlap/limit and Antialias.
- [ ] **Verify** Move Wave, Dir/VarDir and `WhirlVertical`/`WhirlHorizontal`
  versus the parser's `Whirl`; check Collide plane axis/offset, NumSparks
  and nested Sparks at different frame rates.
- [ ] **Verify** LightStyles timing: `effector_light_styles_parse_and_animate_at_10hz`
  tests 100 ms steps; the guide specifies 10 ms. Compare monochrome and RGB.
  Check SunFlares element location, scale and color against `parse_sun_flares`.
- [ ] **Gap:** no general `DeclareMaterial` reader located for Stone, Glass,
  Wood, Water, HotLava, Metal, Poison, Soft, Friction, FootSound, HitSound or
  ExplodeSound. Test fallback to `<Default>` and system effector lifetime
  across map changes and multiplayer consistency checks.

### Procedures

- [x] [Water](../src/renderer/water.rs) parses all 19 documented drop names:
  FixedDepth, PhaseSpot, ShallowSpot, HalfAmpl, RandomMover, FixedRandomSpot,
  Whirly, HorizontalLine, VerticalLine, DiagonalLine1/2, HorizontalOsc,
  VerticalOsc, DiagonalOsc1/2, AreaClamp, RainDrops, LeakyTap and DrippyTap.
  Tests advance shipped water/bump procedures and isolate WaterPhong highlights.
- [ ] **Verify** each drop's coordinates, size, phase, speed, depth and edge
  wrapping; compare U/V dimensions, WaveAmplitude, FrameRate, BumpMapLight,
  BumpMapAngle, PhongRange and PhongSize. Check standalone `Bump` relief
  under moving lights separately from WaterPhong.
- [x] [Generic Sparks](../src/renderer/fire.rs) recognizes 13 guide types:
  Sparkle, Blaze, OzHasSpoken, Cone, Cylinder, RandomCloud, CustomCloud,
  LineLightning, RampLightning, SphereLightning, Wheel, Gametes, Sprinkler.
  Tests cover shipped animation, Blaze emission and RampLightning decay.
- [ ] **Gap:** no generic dispatch found for Burn, Pulse, Signal, BlazeLeft,
  BlazeRight, Cylinder3D, Lissajous, Jugglers, Emit, Fountain, Flocks, Eels,
  Organic, WanderOrganic, LocalCloud or Stars. Add one fixture per type;
  check Heat, Rising, size, frame rate, emission limits and random sequence.

## Authoring and compilation

The runtime consumes compiled SLVs. No native replacement for the complete
`.map` → `.slv` pipeline was located. [Compiler research](ShineMap-compiler.md)
describes the original v50 tool; keep v51 compatibility a separate question.
QuArK installation, artistic advice and historical hardware budgets are
external to the runtime.

- [ ] **Tools:** verify `PakOptimize`, `Stx2img +extract +quarklinks`,
  `datashinetxt.qrk`, custom texture packing and QuArK export compatibility
  using a disposable two-room map. Check `shinemap.ini` directory resolution.
- [ ] **BSP:** parse brushes, face flags, `mapmodel` SMD embedding, inline
  models, `Origin`, `Curved`, `Detail`, `No reper points`, object keys and
  styles. Compare world bounds and object-only updates, including guide
  `-onlyobj` versus recovered `-onlyobjs`. Preserve unrelated lumps.
- [ ] **VIS:** generate portals and PVS with `-fast` and `-level 4`; compare
  visible leaves across the guide's U-shaped corridor and a linked door.
- [ ] **LIGHT:** bake `sunorg`, sun color, point lights, emissive `Light`
  faces, shadows, bounce and lightmaps with and without `-extrawide`.
- [ ] **Integration:** compare combined and independent BSP/VIS/LIGHT runs,
  reload the output and verify `lev` startup. Check logs for outside leaks,
  mixed face contents, leaf/portal errors, unbounded nodes, fog touching
  moving brushes and multiple visible fog sides.

## Deferred: EffectLab.slv test map

Revisit once the [SLV format](file-formats/SLV.md) is better understood.
First validate the original `ShineMap.exe` workflow under Wine in a staged
installation. Compile a small room and verify geometry, collision, visibility
and lighting in both the original game and ShineNative. A complete Rust
compiler port is optional for this approach.

- [ ] Generate `EffectLab.map` programmatically with connected rooms, labelled
  specimens and stable camera positions. Keep the generator and test cases
  under version control so new discoveries can be added and rebuilt.
- [ ] Cover the following rooms. Track missing assets and unsupported
  directives separately so one failed example is easy to isolate.

  | Room | Test cases |
  |---|---|
  | Materials | Standard effects table, static cutouts and two-sided surfaces |
  | Flags | All 15 waving variants, especially `FlagPinkDirtHole` against a contrasting background |
  | Animation | `OverFlareN01`, scrolling, morphing and sequences |
  | Water | Ripples, reflection, refraction and procedural water |
  | Fire | Spark types, lightning and procedural textures |
  | Lighting | Lightmaps, colored lights, coronas and light styles |
  | Mirrors | Reflections, portals and transparency |
  | Atmosphere | Fog boundaries, skyboxes and sky lightning |
  | Particles | Particle types, motion, collision and secondary sparks |
  | Interactive objects | Doors, buttons, lifts, breakables and triggers |
  | Physics | Ladders, collision masks, swimming and jump pads |
  | Gameplay | Pickups, weapons, teleporters and spawn points |

- [ ] Load the same compiled SLV in both engines. Record camera poses,
  timestamps, graphics settings and trigger sequences. Automate screenshot
  comparisons against original-game captures for both ShineNative backends.
  Record gameplay outcomes separately for cases such as collision and respawn.
