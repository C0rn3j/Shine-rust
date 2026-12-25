# ShineRadiant `.map` reader and writer

Static analysis of `/ShineRadiant.exe` in Ghidra, image base `00400000`.
`Bin/srad/ShineRadiant/ShineRadiant.exe` matches the import path and SHA-256
`e1fb325cb4a069ca86f2c15c98b474c48649b8db31045d28a8b21faf08c1b5a2`.
Names and field semantics are inferred. No editor execution or round-trip test.
The progress exporter currently covers the engine, renderer and two compilers;
the editor evidence is recorded here and in Ghidra.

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
`ReadScriptToken` (`00411eb0`, stdcall, result in AL) skips `//` comments,
strips enclosing quotes and splits unquoted text on whitespace. Parentheses
need separate tokens. `HasTokenOnLine` (`00412060`) peeks without advancing:
LF, NUL, `;` or `//` suppress the optional triple. Only this lookahead treats
`;` specially. Once a field is detected the reader attempts all three.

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
an explicit zero**, selects a fallback using the texture float at +0x21ec
and `__ftol` (`00403240`); nonzero values survive. The writer emits all
three integers unconditionally in the classic built-in path. See the pushes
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
to +0x78. `RadiantPair` is three pointers: next, key, value. The classname
search starts at the head, so the last exact `classname` wins here. Exact
`group_info` bypasses postprocessing (`0040d609`), as does a true first
argument (`0040d611`). Writers walk pairs head first, reversing input order
for an otherwise unchanged list. Fixed-size entities can have `origin`
rewritten before output.

Brush order works differently. `0040d4ab` inserts after the embedded sentinel
at entity +8. Writers start at entity +0x14 and follow brush +0x0c back to
the sentinel, restoring input order. Brush +0/+4 belong to a separate list
populated at `0040dcec`. When region filtering is enabled, `0040fd90`
excludes a brush if any minimum (+0x14) exceeds the corresponding region
maximum (`004d70f4`) or any maximum (+0x20) falls below the region minimum
(`004d70e8`). Touching the boundary counts as overlap.

## Brush primitives and patches

`brushDef` dispatches to `0041d880`. After the three plane points come two
parenthesized rows of three floats inside another pair of parentheses, then
the material and optional same-line integer triple. Primitive key/value nodes
are prepended at brush +0x50 and written before the faces. Mixed input has
warning paths. `0050ba48` selects primitive output.

`00403265` passes `isDef2` to `ParseMapPatch`. The built-in reader resolves
the texture or, if `(` comes first, warns and uses `00535318` (`notexture`).
It reads width, height and three more integers. `0045109f–004510c1` consumes
a sixth integer only for `patchDef3`. Both built-in writers emit `patchDef2`
and only the first five integers (`0045121f`, `0045146d`). The sixth field
does not survive as a header field. Its other uses remain unknown.

`RadiantPatch` (0x2830 bytes) stores the six slots at +0 through +0x14,
texture pointer at +0x18 and a 16 by 16 array at +0x1c. Each outer group
advances 0x280 bytes, each inner point 0x28. The first five floats of
`RadiantControlPoint` are serialized as X Y Z S T. `00450e6e` reads five
values; `00450f04` and `00450f17` advance to the next point and group.
The file writer uses the same strides. The storage dimensions alone do
not establish which dimensions the editor accepts.

With `0050ba48` enabled, the reader can prepend a trailing key/value pair
at +0x2828 (`0045115a`); the writer traverses the list after the grid
(`00451611`). The plugin pointer at +0x282c provides separate header
callbacks. Plugin behavior and classic texture +0x21ec remain unresolved.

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
failure. Existing files totaling over 12 MiB trigger a warning after the
save attempt. The caller sets state 2 without checking success (`00412b7f`).
This suppresses another autosave until an edit, while `ConfirmDiscardMapChanges`
(`0041bc40`) still prompts for either nonzero state.
