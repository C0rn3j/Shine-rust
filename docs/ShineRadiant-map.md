# ShineRadiant `.map` reader and writer

Static analysis of `/ShineRadiant.exe` in Ghidra, image base `00400000`.
`Bin/srad/ShineRadiant/ShineRadiant.exe` matches the import path and SHA-256
`e1fb325cb4a069ca86f2c15c98b474c48649b8db31045d28a8b21faf08c1b5a2`.
Names and field semantics are inferred. No editor execution or round-trip test.
The progress exporter includes `/ShineRadiant.exe` (manifest
`progress/shineradiant.json`); editor analysis notes are recorded here and in Ghidra.

| Layer | Read VA | Write VA |
|---|---|---|
| File | `0040f0d0` LoadMapFile | `0040f620` SaveMapFile |
| Entity | `0040d380` ParseMapEntity | `0040dd20` WriteMapEntity |
| Brush | `00402e60` ParseMapBrush | `004033c0` WriteMapBrush |
| Patch | `00450da0` ParseMapPatch | `00451410` WriteMapPatch |

Load initializes the text cursor and loops over entities. The entity reader
calls the brush reader at `0040d49e` and tests EAX for null. Save writes the world first
and passes a filter flag to the entity writer, which calls the brush writer
at `0040e1c5`.

## Classic faces without a plugin

```text
( x y z ) ( x y z ) ( x y z ) material shiftS shiftT rotation scaleS scaleT [contents surfaceFlags value]
```

`InitializeTokenStream` (`00411e90`) resets the line to 1 and clears pushback.
`ReadScriptToken` (`00411eb0`, stdcall, result in AL) skips `//` comments
(without incrementing `g_nScriptLine` on the comment's terminating LF), strips
enclosing quotes without backslash escaping (fatal EOF inside quotes), splits
unquoted tokens on signed bytes `<= 0x20`, and errors when the token reaches
the buffer end (`004e9ef0`, `"Token too large on line %i"`). Parentheses need
separate tokens. `HasTokenOnLine` (`00412060`) peeks without advancing: LF,
NUL, `;` or `//` suppress the optional triple. Only this lookahead treats `;`
specially. Once a field is detected the reader attempts all three.

Ghidra types under `/ghidra-mcp` describe partial in-memory layouts.
`RadiantBrush` (0x54 bytes) points at its first face at +0x2c. Parsing
appends faces and writing follows the same list order.

| RadiantFace (0xa0 bytes) | Meaning |
|---|---|
| +00 | Next face |
| +08 | Nine floats in point order |
| +2c | Material name pointer; writer substitutes `unnamed` for empty text |
| +30, +34, +38 | Shifts and rotation: decimal integer conversion, stored as floats |
| +3c, +40 | Floating-point scales |
| +44, +48, +4c | Three integers; names follow `shinemap/src/map.rs` |
| +80 | Resolved texture pointer |
| +84 | Two rows of three floats for primitive mapping |
| +9c | Alternate plugin data pointer |

The reader seeds contents from texture +0xa8 and surface flags from +0xa0.
An explicit triple replaces both. At `00403210` a zero value, **including
an explicit zero**, selects a fallback using the texture `SurfLight` float
at +0x21ec and `__ftol` (`00403240`); nonzero values survive. The writer emits
all three integers unconditionally in the classic built-in path. See the pushes
at `004037ab–004037bd`; the decompiler hides two variadic arguments.
Consequently a save can materialize defaults and change an explicit zero.
This describes editor behavior; compiler defaults need separate evidence.

`Bin/srad/unnamed.map` has six faces with explicit triples. In the archived
QuArK `terzon01/Source/terzon01.map`, counting lines beginning with `(` after
trimming and containing three `)` gives 2,258 with six tokens after the last
point and 698 with nine (ignoring `//` suffixes). Both forms occur in practice.

## Entities and region saves

`ParseMapEntity(bool skipPostprocess, RadiantBrush *brushList)` takes two
cdecl arguments. File load (`0040f185`) and text import (`00410618`) pass
false and the list at `004e9660`; `00412ed4` passes true and null. Its
12-byte cleanup also pops the preceding token initializer argument. The
error call at `0040d3dc` has a local cdecl override: the original inferred
stdcall purge shifted both arguments by eight bytes in the decompiler.
The first argument slot is reused for a float after the flag test.

`RadiantEntity` is 0xa8 bytes. `0040d554` prepends each key/value node
to +0x78. `RadiantPair` is three pointers: next, key, value. `ParseMapKeyValue` reads the
key from the current token and calls `ReadScriptToken(false)` (same line only)
for the value, duplicating both verbatim with no empty-key check or escaping.
Writers emit `"%s" "%s"\n` (`004d6554`) verbatim. The classname
search starts at the head, so the last exact `classname` wins here. Exact
`group_info` bypasses postprocessing (`0040d609`), as does a true first
argument (`0040d611`). Writers walk pairs head first, reversing input order
for an otherwise unchanged list. Fixed-size entities (`entityClass +0x08 != 0`)
without class flag `0x10` have `origin` rewritten to integer `"%i %i %i"` via
`__ftol` before output (`0040dd20`). Brush entities emit `// brush %i\n`
(`004d6fc0`) indexed from 0 before each written brush.

Brush order works differently. `0040d4ab` inserts after the embedded sentinel
at entity +8. Writers start at entity +0x14 and follow brush +0x0c back to
the sentinel, restoring input order. Brush +0/+4 belong to a separate list
populated at `0040dcec`. When region filtering is enabled, `0040fd90`
excludes a brush if any minimum (+0x14) exceeds the corresponding region
maximum (`004d70f4`) or any maximum (+0x20) falls below the region minimum
(`004d70e8`). Touching the boundary counts as overlap.

## Brush primitives and patches

`brushDef` dispatches to `ParseBrushPrimitive` (`0041d880`) via a
case-insensitive comparison (`004812b0`, `_stricmp`). After the three plane
points come two parenthesized rows of three floats inside another pair of
parentheses (parsed with `0047ff44`, `atof`), then the material and optional
same-line integer triple (parsed with `0047ff39`, `atoi`). Unlike classic
faces, `brushDef` does **not** seed contents or surface flags from the texture
and does **not** apply the zero-value fallback at `texture +0x21ec`. Primitive
key/value nodes are prepended at brush +0x50 and written before the faces.
Mixed input has warning paths. `0050ba48` selects primitive output; the file
writer (`004033c0`) emits `{\nbrushDef\n{\n` while the clipboard/buffer writer
(`00403840`) emits `{\nBrushDef\n{\n` (accepted on read because the check is
case-insensitive).

Three helpers convert between classic texdef parameters and the 2×3 primitive
matrix `m[6]`:

- `ComposeBrushPrimitiveMatrix` (`0041dde0`): `m = [sx*cos(r), -sy*sin(r), -shiftS, sx*sin(r), sy*cos(r), shiftT]` (degrees converted via `pi/180`).
- `DecomposeBrushPrimitiveMatrix` (`0041dd20`): `sx = hypot(m[0], m[3])`, `sy = hypot(m[1], m[4])`, `r = atan2(m[3], m[0]) * 180/pi` (±90° when `|m[0]| < 1e-6`), `shiftS = -m[2]`, `shiftT = m[5]`.
- `RescaleBrushPrimitiveMatrix` (`0041de50`): scales row 0 by `w1/w2` and row 1 by `h1/h2` using texture dimensions at `*(tex + 0x2240) + {0x11c, 0x120}` (defaulting to `2.0` if null).

`00403265` passes `isDef2` to `ParseMapPatch`. The built-in reader resolves
the texture or, if `(` comes first, warns and uses `00535318` (`notexture`).
It reads width, height and three more integers (`+0x08`, `+0x0c`, `+0x10` —
the same three fields written by `ApplyTexdefToSelectedPatches` at `00451db0`
from the Surface Inspector's `contents`, `surfaceFlags`, `value` fields at
`0054f028..0054f030`). `0045109f–004510c1` consumes a sixth integer only for
`patchDef3`. Both built-in writers emit `patchDef2` and only the first five
integers (`0045121f`, `0045146d`). The sixth field does not survive as a header
field. Its other uses remain unknown.

`RadiantPatch` (0x2830 bytes) stores the six slots at +0 through +0x14,
texture pointer at +0x18 and a 16 by 16 array at +0x1c. Each outer group
advances 0x280 bytes, each inner point 0x28. The first five floats of
`RadiantControlPoint` are serialized as X Y Z S T. `00450e6e` reads five
values; `00450f04` and `00450f17` advance to the next point and group.
The file writer uses the same strides. `ParseMapPatch` copies into a `0x1400`-byte
stack buffer (`16 × 16 × 5` floats) with no upper-bound check on `width` or
`height`. The storage dimensions alone do not establish which dimensions the
editor accepts.

With `0050ba48` enabled, the reader can prepend a trailing key/value pair
at +0x2828 (`0045115a`); the writer traverses the list after the grid
(`00451611`).

`patch +0x14` (written only by `patchDef3` at `004510c1`, omitted by both
built-in `patchDef2` writers) is the patch's type/flags word used internally
(e.g. `0x20` checked at `0044f10f` and set at `004537d3`, cleared to `0` at
`0044e78e`).

### Surface-properties plugin hooks (`DAT_0050baa9`)

`DAT_0050baa9` is set to `1` at `00448979` and cleared at `00448d1d`. When
nonzero, metadata I/O delegates to `pluginData` (`face +0x9c` or
`patch +0x282c`):

| Vtable offset | Callers | Role |
|---|---|---|
| `+0x04` | `FreeMapFace`, `RemoveEmptyBrushFaces`, `FreeMapPatch` | Destructor |
| `+0x0c` | `ParseMapBrush` (`00402e60`) | Read classic face metadata |
| `+0x10` | `WriteMapBrush` (`004033c0`), `WriteMapBrushToBuffer` (`00403840`) | Write face metadata (target in `004e8b3c` / `004e8b38`) |
| `+0x24` | `ParseMapPatch` (`00450da0`) | Read patch texture and header |
| `+0x28` | `WriteMapPatch` (`00451410`) | Write patch texture and header (`004e8b3c`) |

`WriteMapPatchToBuffer` (`004511d0`, clipboard) does **not** invoke the patch
plugin callback and always emits the built-in `patchDef2` header.

`CalculatePatchBounds` (`0044c460`) scans control XYZ. `CreatePatchBrush`
(`0044cb60`) expands each zero-extent axis by four units on both sides,
sets face flag `0x20000000` on the bounding brush and links brush +0x34
to the patch and patch +0x281c back to the brush. The reader passes false
for immediate world linking (`004511bb`).

Archived source check: all 207 `ht_dm1.map` and 21 `ht_dm2.map` patches
were `patchDef2`, with width outer groups and height five-number tuples
per group. The samples include both 5×3 and 3×5. All three trailing header
integers were zero, so these files cannot establish their meanings.

## Clipboard text

`CopyRadiantClippings` (`00468330`) calls `WriteMapClippings` (`00410b20`).
The buffer writer (`0040e4c0`) requires at least one brush on the selection
list (`004e9608`) and emits only selected brushes for brush entities.
`00403840` and `004511d0` write brushes and patches through the variadic
`AppendFormattedMapText` (`00410bc0`), which writes the formatted bytes
without the terminating NUL. The clipboard format `RadiantClippings` holds
a little-endian 32-bit byte count followed by that text. Paste (`00468450`)
adds a NUL and passes the text to `ImportMapText` (`00410590`), reusing
the file reader's tokenizer and entity parser.

### Text import, prefabs and selection saves

`ImportMapText` (`00410590`) is shared by clipboard paste and file import:

- Imported `worldspawn` brushes are unlinked from the parsed entity and merged
  directly into the existing `g_pWorldEntity` (unlike `LoadMapFile`, which
  replaces `g_pWorldEntity`).
- For non-world entities, colliding `target` and `targetname` values (checked
  against existing entities via `FindEntityWithKeyValue` at `0040ecc0`) are
  remapped consistently within the import batch using a `CMap` table. New names
  come from `GenerateUniqueTargetName` (`00410500`), which scans existing
  `targetname` (or `target` when empty) values with `atoi(value + 1)` and
  formats `t%i` (`004d734c`) using `max + 1`.
- Each imported brush is then rebuilt (`004018a0`) and selected (`004138d0`),
  and `g_nMapEditState` is set to 1.

`ImportMapFile` (`00410950`) reads a file with `ReadFileIntoBuffer`, calls
`ImportMapText`, rebuilds brushes, and discards empty-face brushes or brushes
strictly smaller than preference `+0x220` when `+0x224` is enabled.
`SaveSelectedMapFile` (`00410a80`) writes `g_pWorldEntity` and all entities
using `WriteSelectedMapEntity` (`0040e230`), which emits only brushes present
in the selection list (`004e9608`) and skips entities with no selected brushes.
It does not rotate `.bak` files. Both the `.map` selection dialogs
(`OnLoadMapSelection` `00444360`, `OnSaveMapSelection` `00444430`) and the
`.pfb` prefab dialogs (`OnLoadPrefab` `00446a60`, `OnSavePrefab` `00446930`)
route directly to these two functions; prefabs are plain `.map` text files.
The prefab dialogs default to preference `+0x238` (`PrefabPath`), falling back
to `GetCurrentDirectoryA`.

## Entity class flags and `worldspawn` conversion

The `QUAKED` definition parser (`0040bb90`) sets bitflags at class offset
`+0x168`:

| Bit | Class match (case-insensitive) | Observed effect |
|---|---|---|
| `0x02` | `team_ctf*` (and related player starts) | Player/team spawn class |
| `0x04` | `path` | Path node class |
| `0x08` | `map_model` | Uses `model` bounds (`0040c910`) and `angle` rotation when creating/updating the entity brush |
| `0x20` | `map_effect`, `clienteffect` | Effect entity class |

When committing a newly created entity (`0044aeb5`) whose `classname` is
`worldspawn` while `g_pWorldEntity` already owns brushes, the editor logs
`Commiting worldspawn as func_group\n` and rewrites its `classname` to
`func_group` before appending it to the entity list.

## File load, world selection and cleanup

`LoadMapFile` clears the current map (`0040f10a`) before opening the input.
`ClearCurrentMap` (`0040ef20`) can offer to copy a selection; the flag at
`004e9abc` gates pasting it back at `0040f30f`. `ReadFileIntoBuffer`
(`0047e530`) opens `rb`, allocates length + 1 and terminates the bytes with
NUL. An open failure returns -1 with a null buffer. The loader then reaches
the same world check as end of input.

- Exact `worldspawn`: warn on duplicates and replace `g_pWorldEntity`
  (`0040f1d7–0040f1ec`). There is no brush merge at this assignment. If no
  world was found, `0040f294` calls `CreateNewMap`, which clears the parsed
  state and constructs a fresh `worldspawn`.
- Exact `group_info`: `ImportMapGroup` (`0043b570`) transfers the pair list
  into a 12-byte `RadiantGroup` (next, pairs, tree item) and prepends it to
  `0053ac48`. The loader frees the original entity. `WriteMapGroups`
  (`0043b8e0`, format `004dcc58`) emits groups head first after ordinary
  entities, retaining only `classname` and `group`. Extra keys are lost.
  `func_group` follows the ordinary entity path. The five archived
  `custom-maps/*/Source/*.map` files contain 55 exact `func_group` entries
  and no exact `group_info` entries, so the latter finding is static only.
- Other entities: append at `0040f248` using the sentinel at `004e9500`.
  Save walks +4 in input order. It caches the next pointer before freeing
  non-world entities with empty **in-memory** brush lists (`0040f7f7`).
  A point entity can have an editor brush even when its text has no brushes.

After rebuilding each active brush, `0040f350` rejects an empty face list.
If preference +0x224 is enabled, `IsBrushTooSmall` (`0040ed80`) also rejects
any brush with an axis extent strictly below the float at preference +0x220.
Both paths free the brush at `0040f383`. The threshold's default is unknown.

The initial camera search (`0040f3a3–0040f425`) takes the first exact match
in list order for each successive class: `info_player_start`,
`info_player_deathmatch` (queried twice), `team_CTF_redplayer`,
`team_CTF_blueplayer`, `team_CTF_redspawn`, `team_CTF_bluespawn`.
The chosen `origin` feeds both views and `angle` feeds camera yaw.

## Material properties, default flags and `SurfLight`

`ParseMaterialMapProperties` (`00429dc0`, keyword table at `004d9430`) reads
material script keywords and populates the texture struct fields copied onto
classic brush faces by `ParseMapBrush`:

- **`texture +0x21ec` = `SurfLight`** (case `0x15`, float). This is the value
  truncated via `__ftol` when a classic face has `value == 0`.
- **Other scalar fields:** `LMRes` (`0x02`) → int `+0x21d0`; `NoSkyLight`
  (`0x0d`) → `1` at `+0x2204`; `SurfColor` (`0x16`) → `+0x21f0`; `SurfLStyle`
  (`0x17`) → int `0..127` at `+0x2200` (out-of-range reset to `0`).

| Keyword | Case | `surfaceFlags` (`+0xa0`) | `contents` (`+0xa8`) |
|---|---:|---|---|
| `TransHole` | `0x01` | `0x00800000` | — |
| `Sky` | `0x03` | `0x00000004` | — |
| `NoImpact` | `0x04` | `0x00000200` | — |
| `NoDraw` | `0x14` | `0x00000080` | — |
| `Hint` | `0x13` | `0x00000100` | — |
| `NoLightmap` | `0x11` | `0x00200000` | — |
| `NoDamage` | `0x12` | `0x01000000` | — |
| `Structural` | `0x05` | — | `0x00000800` |
| `Fog` | `0x06` | — | `0x80000080` |
| `AreaPortal` | `0x07` | — | `0x80008000` |
| `Trans` | `0x08` | — | `0x10000000` |
| `Origin` | `0x09` | — | `0x81000000` |
| `Water` | `0x0a` | — | `0x80000020` |
| `Slime` | `0x0b` | — | `0x80000010` |
| `Lava` | `0x0c` | — | `0x80000008` |
| `NoSolid` | `0x0e` | — | `0x80000000` |
| `PlayerClip` | `0x0f` | `0x02000000` | `0x80010000` |
| `MonsterClip` | `0x10` | — | `0x80020000` |

## Full save, region export and autosave

`SaveMapFile(path, regionOnly)` prompts for a null or empty path. Full saves
strip the extension, append `.bak`, delete the previous backup and move the
original before opening the target in `w` mode (`0040f739–0040f79c`).
Neither backup result gates the open. An open failure logs an error and
skips serialization. A successful open leads to world output, numbered
entity comments starting at 1, group records and close. The comment precedes
the region test, so a filtered entity can leave a comment alone.

Region saves skip backup rotation. Two separate conditions matter:

- `regionOnly` makes `WriteMapEntity` replace each exact `info_player_start`
  reaching it with just the classname, integer camera XYZ and integer yaw
  (`0040ddbe–0040de4f`). This precedes overlap filtering. Other entities
  need at least one overlapping brush; each emitted brush is tested again.
- With `g_bRegionActive` also set, `AddRegionWalls` (`0040fb20`) builds four
  temporary `REGION` brushes, one per X/Y side. Each spans 16 units outside
  and one inside, extends 16 past both ends on the other horizontal axis,
  and covers Z from -131072 to +131072. The loop at `0040fd32` links them
  to the selection and world. `0040f862` frees them after output closes.

`g_nMapEditState` (`004e9ab4`) has three observed values. Load and save
clear it to 0; `MarkMapModified` sets 1. `CheckMapAutosave` (`00412a50`)
requires 1, a prior timestamp and elapsed time strictly above the configured
minutes × 60000. When enabled it calls full save with the project `autosave`
key, or `SaveMapSnapshot` for a named map with snapshots enabled. Snapshot
names use `snapshots` and `%s.%i`, probing from zero until the first open
failure. Existing files totaling over 12 MiB (`0xc00000`) trigger a warning after the
save attempt (the message string at `004d7568` still reads "4 megabytes"). The caller sets state 2 without checking success (`00412b7f`).
This suppresses another autosave until an edit, while `ConfirmDiscardMapChanges`
(`0041bc40`) still prompts for either nonzero state.

## Save dialogs, formatting and `qbspdll.dll`

- **Default extension (`AppendDefaultExtension`, `0043a2b0`):** Scans backward
  from the end of the path stopping at `/`. If no `.` is found in the basename,
  it appends the default extension (`.map` or `.reg` from
  `ShowSaveMapOrRegionDialog`, `0041be90`).
- **Brush number and patch control-point formatting (`WriteMapBrush`,
  `004033c0` / `00403840`; `WriteMapPatch`, `00451410` / `004511d0`):**
  Plane coordinates, `scaleS`/`scaleT`, and patch control-point `X Y Z S T`
  floats are printed with `%i` when `(float)(int)__ftol(x) == x` and `%f`
  otherwise. `shiftS`, `shiftT` and `rotation` are always truncated to `%i`.
- **BSP compilation pipeline (recovered from unanalyzed block
  `00419eb0..0041a62c`):**
  - `RebuildBspCommandsMenu` (`0041c080`) populates the BSP menu from project
    entity keys starting with `bsp` (IDs `61000+`).
  - `RunBspCommand` (`00419fb0`) expands macros via `ExpandBspCommandMacros`
    (`00419c20`): `!` → project `rshcmd`, `$` → forward-slash map path, `@` →
    `"`. It saves the full map (`SaveMapFile(path, false)`),
    and when `g_bRegionActive` is set also saves a `.reg` copy with
    `SaveMapFile(regPath, true)`.
  - If the project entity has a non-empty `rshcmd` key and a
    `ShineMap Process Client` window is found (via `FindWindowA` /
    `EnumChildWindows` callback `00419f30`), commands split on `&&` are sent
    with `GlobalAddAtomA` + `PostMessageA` (`Q3MPC_AddCommand`, registered by
    `RegisterQ3MpcMessage` at `00419f80`).
  - Otherwise `&&` is replaced with ` >>%TEMP%\junk.txt\r\n`, written to
    `%TEMP%\se1bsp.bat`, and launched via `CreateProcessA` (or a worker thread
    when preference `+0x1ec` is nonzero).
  - `PollBspProcessCompletion` (`0041c360`) waits until exit code != `0x103`,
    logs `%TEMP%\junk.txt` and runtime, calls `LoadMapPointfile()` (`.lin`),
    and if `RunShine` (`prefs +500`) is `1`, optionally copies the map and
    launches it via `WinExec`.
- **`map_model` entity keys (`LoadEntityModelBounds`, `0040c910`):**
  Reads `model`, `action`, `scale` (float, default `1.0`), and `frame` (int),
  and includes a legacy `.md3` → `tga` extension check.
- **In-process BSP entry (`RunQbspDllFullProcess`, `00457e40`):** Always calls
  `FreeLibrary` + `LoadLibraryA("qbspdll.dll")` to reload the DLL, resolves
  `FullProcess`, and forwards three arguments. Invoked from the recovered
  worker thread `RunQbspDllThreadProc` (`00419ee0`).
- **Project file (`LoadProjectFile`, `00412c30`):** Substitutes `$SEPROJPATH`
  (`004d7680`) with the project directory, parses the file as a single `.map`
  entity via `ParseMapEntity(true, null)`, expands relative paths with
  `GetFullPathNameA` for `basepath`, `remotebasepath`, `entitypath`,
  `texturepath`, `autosave`, and `mapspath` (`004d74d0..004d74e8`), and reads
  `brush_primit` (`004d765c`) to select brush-primitive mode.
- **Pointfile leak path (`LoadMapPointfile`, `00412440`):** Strips the
  extension from `g_szCurrentMapPath` and appends `.lin` (`004d7484`).
- **Entity definition files (`LoadEntityDefFile`, `0040c2e0`;
  `ReloadAllEntityDefs`, `0040c4b0`):** Scan for `/*QUAKED` blocks and pass
  each to `ParseEntityClassDef` (`0040bb90`). Missing classes requested by a
  map fall back to placeholder `QUAKED` definitions synthesized by
  `FindOrCreateEntityClass` (`0040c7e0`).
