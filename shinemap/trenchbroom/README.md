# Authoring Hired Team: Trial Gold levels in TrenchBroom

Start with a working copy of [room.map](room.map). It has a sealed room,
a player start, a light, a curved patch and a rotated wall texture.
The [compiler guide](../../docs/ShineMap-compiler.md) covers building
ShineMap, recovering existing levels and other compiler options.

## Install

The manual **Build ShineMap** workflow publishes `ShineMap-TrenchBroom`
once per run alongside the platform-specific compiler downloads. Extract
the editor archive and the compiler for your platform. On Linux and macOS
run `chmod +x ShineMap` in the extracted compiler directory. The editor
archive contains this guide, the profiles, the example and the smoke test.
The linked repository docs and the separate `stxtool` are available in
the source repository.

1. Close TrenchBroom. Copy the entire [Shine](Shine) directory into the
   user games directory so that `games/Shine/GameConfig.cfg` exists.
   Back up any existing Shine profiles first.

   | OS | User games directory |
   | --- | --- |
   | Linux | `~/.TrenchBroom/games/` |
   | Windows | `%APPDATA%\TrenchBroom\games\` |
   | macOS | `~/Library/Application Support/TrenchBroom/games/` |

2. Create an editor project directory containing `Data/Textures/`. Copy
   `a_city_1.stx` from your installation into it. Add other STX archives
   as needed. For levels using effectors or models, copy `Data/Effectors/`
   and `Data/models/` alongside `Data/Textures/`.
3. Generate PNG previews with [stxtool](../../docs/file-formats/STX.md).
   From the project directory, with `stxtool` on PATH:

   ```sh
   stxtool unpack Data/Textures/a_city_1.stx Data/Textures/a_city_1 --png
   ```

   Repeat per archive, matching the folder to the archive stem. The editor
   displays `a_city_1/Vil1` from `Data/Textures/a_city_1/Vil1.png`.
   ShineMap reads the STX itself. Editing the PNG alone won't change a build.
4. Open TrenchBroom's game preferences, select **Hired Team: Trial Gold**, set the game
   path to the project directory containing `Data`, and set the `shinemap`
   tool path to the ShineMap executable.
5. Open your copy of `room.map`. **Quake3 (legacy)** supports both
   brush-only maps and maps with `patchDef2` curves. Avoid Valve axes
   and brush primitives.

If upgrading from the old **Shine** entry, recheck both paths in game
preferences. For existing MAPs, change the first line from `// Game: Shine`
to `// Game: Hired Team: Trial Gold` so the editor selects the renamed game.
For brush-only maps saved with the previous configuration, replace
`// Format: Quake2` with `// Format: Quake3 (legacy)` in a backup copy
before opening it. The brush coordinates and texture fields stay the same.

## Compile

To test the ten profile commands outside the editor, run
`python3 shinemap/trenchbroom/check_profiles.py target/release/ShineMap`
from the repository root (use `ShineMap.exe` on Windows). This uses
`room.map` and synthetic texture dimensions in a temporary project.
From the extracted editor archive, use `python3 check_profiles.py /path/to/ShineMap`.
The check changes the light from 300 to 80, verifies edited object
exports, checks each base SLV is preserved and compares Relight byte for
byte with Objects followed by a separate LIGHT pass. It also compares
VolumeRelight with a fresh build of the edited room. Editor export and texture
previews still require TrenchBroom. The manual ShineMap build workflow
runs this check on Linux, Windows and macOS.

Use **Run → Compile Map** and choose a v50 or v51 profile. Each profile
exports the current map with editor metadata stripped. Reserve
`<name>-compile.map` for this export: TrenchBroom replaces it on each run.
Keep your editable source under a different name.

| Profile | When to use it | Example output |
| --- | --- | --- |
| FastVis | Preview geometry with approximate visibility and traced lighting | `<name>-v50.slv` |
| FullVis | Build with exact visibility and traced lighting | `<name>-v50.slv` |
| Objects | Edit entity properties without changing baked lighting | `<name>-v50-objects.slv` |
| Relight | Edit lights and rebake while keeping the existing visibility | `<name>-v50-relit.slv` |
| Volume (v51) | Build with exact visibility, volume lighting and one radiosity bounce | `<name>-v51-volume.slv` |
| VolumeRelight (v51) | Rebake the Volume build after editing lights | `<name>-v51-volume-relit.slv` |

Objects and Relight read the matching FastVis or FullVis output in the
map directory. Keep that base file in place. Each run applies the current
MAP to the base, so changes from earlier runs must still be in the MAP.
Rebuild after geometry or material edits. Relighting a FastVis build
keeps its approximate visibility.

VolumeRelight reads `<name>-v51-volume.slv`. Both volume profiles use
`-vol -radiosity 1 -x87` for the original compiler's color rounding.
For direct light alone, change `-radiosity 1` to `-radiosity 0` in both
profiles. Extra bounces can take several minutes on large maps.

For a spotlight, use the same spelling and case for the light's `target`
and the destination's `targetname`. v50 requires an exact match; v51
ignores ASCII case. The first matching entity supplies the aim point.
After moving it, use Relight. For linear point lights in a map targeting
both versions, check both linear attenuation flags (`8` for v50, `1`
for v51). On spotlights these flags change grid lighting only.

If you plan to run the original v51 LIGHT on a Rust BSP containing
patches, add `--legacy-bugs` to the BSP command. On `room.map`, the
original expects a 9×11 patch lightmap and aborts with `Patch lightmap
miscount` on the default symmetric 9×9 grid. Rust LIGHT supports both.

Move the previous **output** before repeating a profile or switching
between FastVis and FullVis. An existing output raises `File exists`
in the compile window and remains intact.

### Find a leak in TrenchBroom

Duplicate FullVis in **Run → Compile Map**. Keep the export task and
replace the tool parameters with:

```text
--format 51 --textures "${GAME_DIR_PATH}/Data/Textures" --check-leaks "${MAP_BASE_NAME}-compile.map" "${MAP_BASE_NAME}-v51.lin"
```

For v50, change `51` to `50` in both places. If the BSP profile uses
`--legacy-bugs`, add it here too. A leak makes the task fail and writes
a `.lin` file beside the MAP. Choose **File → Load Point File** and
open that file to see the path from outside to the reported entity.
Move or delete the old trail before checking again. A sealed room
produces no trail. If the compiler reports no usable entity origin,
place a player start inside the room and clear of solid brushes.

### Resume long exact VIS builds

In **Run → Compile Map**, duplicate the FullVis profile. At the start
of its tool parameters, add `--vis-checkpoint "${MAP_BASE_NAME}-v50.vis"`
for v50 or `--vis-checkpoint "${MAP_BASE_NAME}-v51.vis"` for v51.
Use a trusted local project directory. Keep the checkpoint separate
from the MAP and SLV, and only reuse files you created yourself.

Run the same profile again after interruption. The compile log reports
how many directed portal rows were reused. Light edits can reuse the
same rows; LIGHT still runs from the beginning. If a geometry edit or
VIS option changes the portal data or settings, move the old checkpoint
aside and start a new one. FastVis cannot use checkpoints.

### Static effector previews (optional)

After unpacking PNG previews, close the editor and run this from the
editor archive directory with Python 3.8 or newer:

```sh
python3 effector_previews.py /path/to/ShineMap "/path/to/project/Data" --format 51
```

Use `--format 50` for the older SES rules. The helper calls ShineMap's
`--list-effector-images` command on `Data/Effectors`, matches names
against unpacked PNG or TGA files in `Data/Textures`, and creates
`Data/ShinePreviews.zip`. TrenchBroom reads this package automatically.
Keep it in the editor project. Move the previous ZIP out of `Data` before
regenerating. The compiler and game still need the original SES and STX
files.

The material browser shows lowercase aliases using the compiler's
`MapTexture`, layer or first sequence frame. Existing loose previews win.
Missing images and unsupported names are skipped. This gives a static
texture for placement; blending, animation, lightmaps and client effects
are visible only in game. The command parses all scripts, so an invalid
definition can prevent generation even if the current map never uses it.

### Rigid model previews (optional)

For `map_model`, keep the `model` property relative to `Data/models/`,
including `.smd`. Create the corresponding directory under
`Data/ShineModels/` and append `.obj` to the preview filename. For
example, from the project directory for `model` = `level/rlauncher.smd`:

```sh
mkdir -p Data/ShineModels/level
ShineMap --export-model-preview Data/models/level/rlauncher.smd Data/ShineModels/level/rlauncher.smd.obj
```

Reopen the map with **Show point entities** and **Show point entity
models** enabled. Match spelling and case, using `/` in the property.
The FGD loads the OBJ for placement. It shows the rigid bind pose using
TrenchBroom's fallback material; a missing diffuse texture warning is
expected. Animation and game skins are omitted. The compiler reads the
original SMD. Keep the OBJ out of game distributions.

When a recovered level lacks a rigid model, you can use the first
embedded placement to make a local compiler input and preview:

```sh
ShineMap --recover-model Data/Maps/PONR.slv tank.smd Data/models/tank.smd
ShineMap --export-model-preview Data/models/tank.smd Data/ShineModels/tank.smd.obj
```

Create the destination directories first. This assumes one mesh per
`map_model` in entity order. Check the preview: the SLV loses ownership
information, animation and the original bone hierarchy.

### Play after compiling (optional)

Use a separate, trusted game installation with the repository's 32-bit
Rust `Bin/Shine.exe`, original `Bin/ShineEng.dll` and `Bin/RendOGL.dll`,
and a writable `Data/Maps/`. Install the map's assets in that copy too.
The Rust launcher supplies the startup command hook. On Linux, configure
Wine and its prefix before starting TrenchBroom.

In **Run → Compile Map**, duplicate a FullVis profile, then append a
**Run Tool** task after ShineMap. Set the tool path to Python 3.8 or
newer. For v51 use these parameters with your own absolute paths:

```text
"/path/to/preview.py" --game "/path/to/test installation" "${MAP_BASE_NAME}-v51.slv"
```

For v50 change the suffix to `-v50.slv`. Leave the working directory at
`${MAP_DIR_PATH}`. Keep **Stop on nonzero error code** enabled for ShineMap
and disable it only for the final preview task: the launcher returns 1
even after a normal quit. Check the compile console and `Bin/shine-rust.log`
for launch failures. Add `--port 32803` if the default UDP port is busy.

The [helper](preview.py) copies the compiled file to a unique `tb*.slv`
in the test installation, starts Deathmatch and removes the copy when
the game exits. Quit the game before closing the editor or stopping the
task. A forced termination can leave the temporary copy behind.

### Compiling a saved map directly

You can also pass a saved map directly to ShineMap. From the project
directory, for example:

```sh
ShineMap --textures Data/Textures --output room-v50.slv +bsp +vis -fast +light room.map
```

ShineMap follows the supplied profiles' layer rules. **Hidden and locked
layers still compile.** Set **Omit from export** to exclude a layer and
its nested groups, geometry, lights and other entities. Omitting the
default layer keeps the world settings. The compiler strips `_tb_`
properties before looking up materials and assigning model numbers.
Keep the saved MAP for future editing: an SLV cannot restore the hierarchy.
Duplicate IDs within a container type, missing parents and cycles stop
the build. The same rules apply to diagnostics and `-onlyobjs`.
Customized editor export tasks such as entity filters are separate.

`ShineMap --decompile-map input.slv recovered.map` and `--rewrite-map`
add the game and format comments automatically. Keep the original file:
TrenchBroom can reorder faces, and saving can change compiler-specific
data. Check curves, groups and legacy text before relying on an editor
round trip. The FGD covers common entities; its boxes are editing aids.

If diagonal textures turn when rebuilding, try
`ShineMap --decompile-map --preserve-axes input.slv recovered.map`.
This adjusts the spacing of points defining 45° faces to preserve the
compiler's texture and lightmap axis choices. Run a full build after the change.
Use [rigid model previews](#rigid-model-previews-optional) for placement
and check animations in game. When recovering a v50 level, review any
brush IDs reported by `--decompile-map`: the exporter clears `Trans` on
fully hidden solids that would otherwise compile as windows.
For recovered v50 maps with translucent surfaces, duplicate the v50
profiles and add `--keep-v50-contents` before `+bsp` in each compiler
command, including Objects and Relight. This preserves older collision
values on solid and liquid brushes. Leave it off when authoring new maps.

For an unchanged v50 `Orcstone` reconstruction, run
`ShineMap --restore-inline-collision Data/Maps/Orcstone.slv rebuilt.slv playable.slv`
after lighting. This restores four zero-thickness collision brushes that
TrenchBroom cannot represent. Keep the original and the profile output
for future builds. The command requires matching objects and inline
geometry and writes a separate file for the game.

For `Summoning`, the omitted brush belongs to the world. After lighting,
use `ShineMap --restore-world-collision Data/Maps/Summoning.slv rebuilt.slv playable.slv`.
The original v50 archive and a unique matching world leaf are required.

## Recover patch parameters after saving

**TrenchBroom 2026.2 resets patch header parameters on save**
([upstream issue #5673](https://github.com/TrenchBroom/TrenchBroom/issues/5673)). A
test with `( 3 3 16777217 33 77 )` saved as `( 3 3 0 0 0 )`. ShineMap warns
about nonzero headers on export. Keep the pre-editor source as `backup.map`.
For sources with includes, first use `ShineMap --rewrite-map source.map backup.map`.
Edit a separate copy, save it as `edited.map`, then run:

```sh
ShineMap --restore-patch-headers backup.map edited.map restored.map
ShineMap --textures Data/Textures --output restored.slv +bsp +vis -fast +light restored.map
```

Compile the restored file directly. Saving it again in the affected editor
can erase the fields again. The command accepts standalone maps and writes
only to a fresh path. It copies the three numeric tokens into zeroed headers,
preserving other edits, comments and formatting. Reordering patches is fine.
Only use a backup of the same map: matching relies on the entity's `classname`,
`targetname` and `origin`, material spelling, grid dimensions and XYZ/ST
at compiler precision. Missing, changed or duplicate matches for a nonzero
backup header and conflicting edited values stop the operation. For a moved
or retextured patch, inspect the backup and transfer the fields manually.

## Verified scope

TrenchBroom 2026.2 on Linux loaded the user configuration, FGD and PNG
previews. A six-brush room with a patch retained the face parameters
`7 -3 30 0.5 0.5 1 2 77` and XYZ/ST controls after saving. The last
number is a source value. Both original compilers clear it in `STexInfo`
on this slick surface because it does not emit light. The second
save after reopening matched the first byte for byte. All eight profiles
ran inside the Linux editor on `Test Project/Test room.map`. ShineNative
loaded all eight outputs. Each format produced identical files for this
unchanged room. Repeating a build with an existing output reported exit
code 1 and preserved the SLV. Both FullVis outputs rendered through 35
simulated seconds with the original engine and renderer DLLs under Wine
using the Rust launcher. Both FullVis profiles with the optional preview
task launched `Rotate room.map` under Wine, reached 30 simulated seconds
and removed their temporary copies. The v50 client also displayed a
connection timeout warning. Windows and macOS editor runs remain open.

The two additional v51 profiles ran in the same Linux editor on
`Volume room.map`. Volume matched a direct build (9,431 bytes). After
changing the light from 300 to 80 and reopening the map, VolumeRelight
matched a fresh build (9,418 bytes) and preserved the base archive.
ShineNative loaded both. Both runs with the original engine and renderer
DLLs reached 40 seconds with baked lighting enabled. The 680×305 spawn
crop darkened from mean RGB (97.6, 86.1, 70.2) to (38.7, 34.0, 27.6).
All ten compiler commands also passed outside the editor on Linux and
Windows GNU under Wine.

The stock material browser displayed both `demo/wall` and `redwall`
from a generated ZIP using two distinct `a_city_1` images. With the
`ht_dm2` overlay and just `lens` and `t09` unpacked, the v51 helper
generated 114 aliases, including `flare1` and `lensflaren01`.

The editor saved a linked duplicate of a wall translated 32 units along
X, then moved the 3×3 patch 16 units along X. After each save, direct
FullVis builds matched the editor exports byte for byte in both formats.
The saved coordinates already include the group translation; applying
`_tb_transformation` again would move the wall twice. Rotating a linked
wall 180° around Z and then lowering just the center patch control from
Z=112 to Z=96 also matched both FullVis profiles after each edit. Both
reconstructed maps retained the new control and its original ST values.

Direct builds matched both profiles byte-for-byte on two layer tests:
a hidden ceiling with a grouped arch and a separate excluded light, and
a room on a custom layer with the default layer excluded. All four
`-onlyobjs` updates also matched. ShineNative loaded all eight outputs.
Appending ` edit` to a `message` containing both `E9` and `C3 A9` in
the Entity inspector preserved both byte sequences in the saved MAP
and in both SLV object exports. The inspector displayed the UTF-8 bytes
as two characters, so check the encoding before replacing legacy text.

The #5673 reproduction recovered byte-for-byte, including both v50 and
v51 builds before and after repair. Separately, simulating a reset of all
2,222 patch headers across 31 decompiled levels restored all 31 sources
exactly. That simulation did not run the full levels through TrenchBroom.
