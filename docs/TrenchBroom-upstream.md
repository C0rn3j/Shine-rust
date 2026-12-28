# Hired Team: Trial Gold — TrenchBroom contribution checklist

**Goal:** A mapper can use stock TrenchBroom to create a level, compile it
with ShineMap and play it in Hired Team: Trial Gold. Start the upstream
discussion now. Use this checklist before submitting the game definition.
See the [installation guide](../shinemap/trenchbroom/README.md) and
[compiler verification history](ShineMap-implementation.md).

## Agree on scope and licensing

- [ ] Follow the [contribution guidelines](https://github.com/TrenchBroom/TrenchBroom/blob/master/CONTRIBUTING.md).
  Open a game support issue and agree on scope with the maintainer before
  preparing a PR. Explain the external compiler, texture preparation and
  patch limitation. Include a screenshot and a reproducible room build.
- [ ] Propose [GameConfig.cfg](../shinemap/trenchbroom/Shine/GameConfig.cfg)
  and [Shine.fgd](../shinemap/trenchbroom/Shine/Shine.fgd), following
  [Quetoo's layout](https://github.com/TrenchBroom/TrenchBroom/tree/master/app/TrenchBroom/resources/games/Quetoo).
  Agree on directory and FGD names. Preserve the display name
  `Hired Team: Trial Gold` and document migration from `games/Shine/`.
- [ ] Document authorship, source material and compatible licensing for
  the config and FGD. Review and understand all contributed changes,
  including AI-assisted work, before submission.
- [ ] Establish redistribution rights for [Icon.png](../shinemap/trenchbroom/Shine/Icon.png),
  converted from the original executable icon. Otherwise omit it and its
  config reference or supply an independently licensed replacement.
  Exclude proprietary textures, models, binaries and editor definitions.
- [ ] Propose all ten [compilation profiles](../shinemap/trenchbroom/Shine/CompilationProfiles.cfg)
  alongside the game definition. Agree on a smaller default set if preferred.
  See [upstream's discussion of built-in profiles](https://github.com/TrenchBroom/TrenchBroom/issues/2033).
  Keep example maps, setup, preview helpers and binaries in Shine-rust.
  Test upgrades without duplicate entries or lost user settings.

## Choose the MAP format

**Recommendation: offer only `Quake3 (legacy)` for new maps.** The current
config also offers `Quake2` for brush-only sources. TrenchBroom's
[parser](https://github.com/TrenchBroom/TrenchBroom/blob/master/lib/TbMdlLib/src/StandardMapParser.cpp)
uses `parseQuake2Face` for both formats, and its
[writer](https://github.com/TrenchBroom/TrenchBroom/blob/master/lib/TbMdlLib/src/MapFileSerializer.cpp)
uses `Quake2FileSerializer` for both. Quake3 (legacy) additionally reads
`patchDef2`. The editor format is independent of SLV output version 50 or 51.

- [x] Use `Quake3 (legacy)` in [room.map](../shinemap/trenchbroom/room.map)
  and rewritten/decompiled MAP headers.
- [ ] Test a Quake3 (legacy)-only config with brush-only MAPs both without
  a format comment and with `// Format: Quake2`. Check automatic selection,
  save/reopen, texture offsets, rotation, scales and all three face fields.
  Compare compiled geometry in both SLV versions.
- [ ] Document how to migrate existing Quake2 headers before dropping the
  option. Retain it if testing establishes a compatibility need. Keep
  compiler support for existing brush-only input.
- [ ] Follow up on [#5673](https://github.com/TrenchBroom/TrenchBroom/issues/5673)
  separately. Test save, reopen and compile export with nonzero patch
  parameters. Keep the [backup and recovery instructions](../shinemap/trenchbroom/README.md#recover-patch-parameters-after-saving)
  until the released editor preserves them.

## Audit the FGD and game flags

- [x] Compare exact classnames in the 31 installed SLVs against the FGD.
  Of 12,504 objects, 12,499 match a definition. The 57 shipped names and
  57 declared point/brush classes overlap on 54 names. This measures
  spelling coverage only.
- [ ] Investigate `ammo_` (2), `ammo_electra` (2) and `mapmodel` (1)
  against the original runtime and compiler. Check `ammo_elektra` and
  `map_model` before recommending aliases or exposing likely typos.
- [ ] Verify `trigger_once`, `info_null` and `func_areaportal` with small
  source maps. Distinguish compiler-only helpers from runtime entities.
- [ ] Verify missing properties below against original behavior. Record
  types, units, defaults, valid ranges, version differences and useful
  tooltips. Counts indicate usage, not whether an engine reads the key.

  | Class | Keys and observed counts |
  | --- | --- |
  | `func_breakable` | `respawn_time` (65); compare existing `respawntime` (28) |
  | Pickups, ammo and weapons | `team` (42) |
  | `worldspawn` | `r_nolightstylesflare` (29 across spellings), `r_skycolor` (23), `r_skyflat` (19) |
  | `light` | `_cone` (2); check spotlight targeting and `radius` |

- [ ] Review remaining worldspawn, fog, lighting, mover and pickup fields,
  bounding boxes, colors, spawnflags, and `target`/`targetname` links.
  Check point versus brush placement and pivots. Test missing optional
  model previews with a clean install.
- [ ] Compare every content and surface flag with the original tools.
  Add the missing ladder content bit (`0x20000000`, bit 29); check its
  saved value, compiler output and in-game climbing separately.
- [ ] Check editor visibility and filtering for triggers, ladders, clip,
  origin, detail, nodraw and other utility brushes.
- [ ] Make the class/property audit repeatable with local assets and
  synthetic fixtures. Flag unknown names for review without automatically
  adding them to the FGD.

## Verify a clean installation

- [x] Run all ten profile commands and exercise the profiles in stock
  Linux TrenchBroom 2026.2. A mapper also confirmed compiling and loading
  a map in `Shine.exe`.
- [ ] Provide one command to generate previews from installed STXs.
  Test a ZIP under `Data/` containing `Textures/<pack>/<entry>.png` to
  avoid loose PNGs. Keep STXs available to ShineMap and the original game.
  Check case, duplicate names, palette/alpha, SES aliases and regeneration.
- [ ] Start with fresh preferences and only the proposed upstream files.
  Check game selection, icon if included, `Data` search path, texture
  browser, FGD loading and warnings. Create a new sealed room with a
  start, light, patch and targeted door. Save, reopen and inspect it.
- [ ] Verify the bundled profiles appear and set the `shinemap` tool path.
  Build v50 and v51, play both in a staged game, verify the door and
  lighting, then edit and rebuild. Test paths with spaces, leak trails,
  existing outputs, and optional SES/OBJ previews.
- [ ] Repeat on Windows and macOS. Record editor versions, operating
  systems, exact steps and limitations. Distinguish Wine results from
  native editor tests.
- [ ] Submit a small reviewed PR with setup instructions, evidence and
  asset provenance. Link the separate tools and known limitations.

## Separate follow-ups

- [ ] Discuss native STX, 7z package mounting, SMD previews and configurable
  patch fields as individual upstream proposals if there is interest.
- [ ] Continue setup automation, compile-and-play, SES previews and compiler
  parity in Shine-rust. These can proceed independently of game inclusion.
