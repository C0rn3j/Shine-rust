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
calls the brush reader at `0040d49e` and tests EAX for null. Its own inferred
argument list still includes suspect stack slots. Save writes the world first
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

## Other branches

`brushDef` dispatches to `0041d880` and mixed classic/primitive input has
warning paths. The file writer selects primitive output via `0050ba48`.
Patch input recognizes `patchDef2` and `patchDef3`; the patch writer references
`patchDef2`. Patch version conversion, plugin callbacks and the meaning of
texture +0x21ec remain open.
