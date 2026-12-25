# Authoring Shine levels in TrenchBroom

Start with a working copy of [room.map](room.map). It has a sealed room,
a player start, a light, a curved patch and a rotated wall texture.
The [compiler guide](../../docs/ShineMap-compiler.md) covers building
ShineMap, recovering existing levels and other compiler options.

## Install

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
4. Open TrenchBroom's game preferences, select **Shine**, set the game
   path to the project directory containing `Data`, and set the `shinemap`
   tool path to the ShineMap executable.
5. Open your copy of `room.map`. For new maps select **Quake3 (legacy)**
   to keep classic face projections and `patchDef2`. **Quake2** is for
   brush-only sources. Avoid Valve axes and brush primitives.

## Compile

Use **Run → Compile Map** and choose **ShineMap v50** or **ShineMap v51**.
Both profiles export the current map with editor metadata stripped, then
run BSP, fast VIS and traced LIGHT in the map directory. Reserve
`<name>-compile.map` for this export: TrenchBroom replaces it on each run.
Keep your editable source under a different name.

ShineMap creates `<name>-v50.slv` or `<name>-v51.slv`. Move the previous
output before compiling the same version again. An existing output raises
`File exists` in the compile window and remains intact.

`ShineMap --decompile-map input.slv recovered.map` and `--rewrite-map`
add the game and format comments automatically. Keep the original file:
TrenchBroom can reorder faces, and saving can change compiler-specific
data. **TrenchBroom 2026.2 resets patch header parameters on save.** A
test with `( 3 3 16777217 33 77 )` saved as `( 3 3 0 0 0 )`. ShineMap warns
about nonzero headers on export. Restore them in a text editor and compile
that file directly with ShineMap. Check curves, groups and legacy text
before relying on an editor round trip. The FGD covers common entities;
its boxes are editing aids. SES animations and SMD previews are pending.

## Verified scope

TrenchBroom 2026.2 on Linux loaded the user configuration, FGD and PNG
previews. A six-brush room with a patch retained the face parameters
`7 -3 30 0.5 0.5 1 2 77` and XYZ/ST controls after saving. The second
save after reopening matched the first byte for byte. Both profiles built
`Lit Room.map` (the supplied example renamed to exercise spaces), and
ShineNative loaded both SLVs. Repeating v51 reported exit code 1 and
preserved the existing SLV. Windows and macOS editor runs, automatic
launch and original-game playtesting remain open.
