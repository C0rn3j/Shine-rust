# Ghidra analysis tools

From `shine-rust/` on Linux, use the running project with scripting enabled
(`GHIDRA_MCP_ALLOW_SCRIPTS=1`). The helper uses `GHIDRA_MCP_URL` or
`http://127.0.0.1:8089`. Select `/ShineEng.dll`, `/RendOGL.dll`, `/RendD3D8.dll`,
`/ShineMap_v50.exe`, `/ShineMap_v51.exe` or `/ShineRadiant.exe`. The helper checks the executable
path and Ghidra hash against the selected `Bin/` DLL or the corresponding
[compiler baseline](../../docs/ShineMap-compiler.md). Each project path
has its own cache directory. A Python
`Session` caches the disk hash until the file identity or open epoch changes.
The helper rejects mixed-revision reports and serializes Java launches from
this checkout because the bridge compiles all programs' scripts in one bundle.

```sh
out=$(mktemp -d)
python3 scripts/ghidra_mcp.py /ShineEng.dll audit "$out/boundaries.json"
python3 scripts/ghidra_mcp.py /ShineEng.dll validate "$out/annotations.json"
python3 scripts/ghidra_mcp.py /ShineEng.dll inventory "$out/analysis.json"
python3 scripts/ghidra_mcp.py /ShineEng.dll classes "$out/classes.json"
python3 scripts/ghidra_mcp.py /ShineEng.dll layout /ghidra-mcp/CSVolumeBuhhObject 0xfb8 '{"stage":4012}'
python3 scripts/ghidra_mcp.py /ShineEng.dll stale "$out/hits.json" OldFunction OldGlobal
python3 scripts/ghidra_mcp.py /ShineEng.dll decompile "$out/before" 1005fb90 10061ae0
python3 scripts/ghidra_mcp.py /ShineEng.dll decompile "$out/after" 1005fb90 10061ae0 --compare "$out/before"
python3 scripts/ghidra_mcp.py /ShineEng.dll export-cache
python3 scripts/ghidra_mcp.py /ShineEng.dll check-cache
python3 scripts/ghidra_mcp.py /ShineEng.dll create-struct ExampleObj 0x10 '[{"name":"base","type":"int"},{"name":"value","type":"float"}]' --dry-run
```

`export-cache` writes every non-external decompiled function to the gitignored
`.cache/ghidra/<DLL>/<va>.c` directory along with `manifest.json` keyed by
`sha256` and `change_token` (so `rg` works across the full DLL in milliseconds).
Live `update_progress.sh` runs `check-cache` for both DLLs before writing reports.
Missing, stale or unverifiable caches produce a warning and the update continues.
`SHINE_UPDATE_DECOMPILE_CACHE=1
bash scripts/update_progress.sh` refreshes only outdated or missing caches first.
Offline headless exports warn that freshness is unknown and cannot refresh caches.
`create-struct` creates the struct, immediately moves it to `/ghidra-mcp`
(#721), and asserts its exact byte size.

Use fresh paths without spaces. Keep snapshots outside Git. Add the entire
`scripts/ghidra` directory to Script Manager (category **Shine**) for the
read-only report scripts and their shared classes. Verify
the program manually there. Headless arguments are a new JSON path followed
by any old names for `AuditStaleReferences`. Only the Python CLI runs Git grep.

| Report | Review |
|---|---|
| `audit` | Full boundary and callback scan plus one decompilation per entry. Group `findings` by `reason` and `va`; compare `decompiled_entries` with the function inventory. `decompile-failed` records a failed attempt. |
| `quick` | Same scan without decompilation. Use this for quick feedback after boundary edits. |
| `validate` | Review named functions, explicit comment claims, x86 stack cleanup, global types, overlapping labels, callbacks and structure definitions. Unknown calling conventions, varargs and custom storage skip the cleanup comparison. |
| `inventory` | Inspect `calls`, `class_records`, `code_pointers`, `vtable_candidates` and `typedefs`. Indirect calls retain their operands. Named tables stop at a code reference to another slot, another table label, a non-code pointer or 1024 slots. Verify extent and inheritance independently. Runtime-initialized records may lack static parent values. |
| `stale` | Review literal case-sensitive `hits` in Ghidra and tracked-file matches on stdout. One annotation can appear as both a function comment and a plate. Check addresses before renaming. |

Start with `incoming-flags`, `fallthrough`, `mixed-ret` and `stack-cleanup`.
Intersect `no-references` and `register-or-stack` by VA. The latter records
`unaff_*`, `in_stack_*` and `extraout_*` names from decompiled C. These may
reflect compiler helpers or incomplete prototypes. `unowned-code` follows
contiguous fallthrough until a gap, terminator or padding. `executable-gap`
skips defined data and leading padding. `end_inclusive` bounds a candidate
range; pointer hits give only a target. Review aligned words and references
for initializer, vtable and callback entries, checking for jump tables and
interior labels. Reports never create, merge or rename functions.

### Focused reports

Each command takes a fresh output JSON path. For headless use, set
`-scriptPath` to this directory and pass `-postScript NAME.java OUTPUT.json`.
The MCP bridge copies one Java file at a time, so the helper requests the same
scope directly from the shared implementation.

| CLI | Script Manager / headless | Contents |
|---|---|---|
| `signatures` | `AuditFunctionSignatures.java` | Named function prototype and stack checks |
| `globals` | `AuditGlobalTypes.java` | Types, shadowing and naming |
| `structures` | `ValidateAnnotations.java OUTPUT.json structures` | Broken fields, array layouts and adjusted pointer typedefs |
| `callbacks` | `FindMissingCallbacks.java` | Raw pointers and references without entry functions |
| `unregistered` | `FindUnregisteredFunctions.java` | Executable gaps and instructions outside functions |
| `classes` | `ExportClassHierarchy.java` | Typed records and observed registration edges |
| `vtables` | `ExportVtables.java` | Candidate slots, targets and signatures |
| `calls` | `ExportCallGraph.java` | Call sites keyed by caller, direct destinations and indirect operands |
| `export-cache` | `ExportDecompileCache.java` | Full-program decompiled `.c` cache in `.cache/ghidra/<DLL>/` with `manifest.json` |

`registrations` decodes the selected ShineEng DLL's immediate parent/name
pushes and ECX assignment before the call to `1014c1c0`. Verify `site` before
typing a parent. Other calling sequences and roots with null parents are
omitted. RendOGL has no decoder for that pattern. An empty table does not
establish that a class lacks a parent.

### Annotation evidence

For the full set, run [progress refresh](../../progress/README.md#annotation-review).
It combines `validate`, `audit` and the stale-reference snapshot with Git history.
Use individual commands for faster investigation:

- `signatures` compares explicit calling conventions, numeric parameter counts
  and simple return statements in comments with named functions. It skips
  implicit parameters when counting explicit arguments. Free-form prose can
  describe another function; check the context.
- `globals` checks integer, floating-point, pointer, string, structure and
  array prefixes. It walks initialized typed callback fields and pointer arrays,
  and considers data pointers into unowned executable memory. Uninitialized
  runtime callbacks need separate evidence.
- `audit` uses decompiler high P-code `LOAD`/`STORE` widths, following up to
  12 casts, copies or constant pointer displacements. It records offsets beyond
  a single structure, array boundary or alignment issues and non-integral
  element steps. It stops at dynamic indexes and merged values. Five distinct
  instruction addresses count as substantial use of a placeholder field.
  Check array indexing, combined stores and derived types before changing
  a declaration. Decompilation failures are explicit findings.

`decompile` batches up to 20 entries per request. It prints signatures and
compiler warnings/register hints; `--compare` prints diffs and new hints.
`assert_layout(inventory, path, size, fields)` takes the existing
`ExportProgressInventory.java` JSON and a field-name to byte-offset mapping.

## Edits

`edit VA --prototype 'void __cdecl Example(int count)'` or
`edit VA --variables '{"local_8":{"name":"count","type":"int"}}'` prints
the current signature, proposed request and a token. The preview is local:
Ghidra validates names and types on apply. Repeat the same command with
`--apply TOKEN` only after review. The token binds the request to the
program revision. Coordinate with other editors: the final revision check
and write are separate HTTP requests. A prototype's function name is ignored.

Supply **both** options for a single transaction on one function. For example,
the following preview proposes a more specific name for `ownerHash`:

```sh
python3 scripts/ghidra_mcp.py /ShineEng.dll edit 1005fb90 \
  --prototype 'void __thiscall DetonateSonicProjectile(void)' \
  --variables '{"ownerHash":{"name":"ownerPointerHash","type":"uint"}}'
```

Replace the example with verified names and types. `ApplyFunctionEdits.java`
checks the hash and modification number inside the transaction, applies the
prototype, decompiles again, then resolves variable keys **after** the
prototype change. Failed edits roll back the transaction. Combined requests
support `name` and `type` for existing named locals and explicit parameters
on ordinary dynamic-storage functions. Use the separate variable endpoint
for stack creation. Avoid renaming a variable to another key in the batch.

Review the returned decompilation diff, callers and affected layouts before
saving through Ghidra and refreshing progress. If a timeout or subsequent
decompilation fails, inspect the live state before retrying. Use Ghidra Undo
for an unwanted applied change after confirming it is the latest transaction.
The helper never saves or rolls back another editor's changes.

```sh
python3 scripts/test-ghidra-mcp.py
SHINE_TEST_GHIDRA=1 python3 scripts/test-ghidra-mcp.py
python3 scripts/test-ghidra-edits.py
python3 scripts/test-boundary-audit.py
python3 scripts/test-analysis-report.py
python3 scripts/test-annotation-quality.py
python3 scripts/test-export-progress-mcp.py
python3 scripts/test-progress-report.py
```

The opt-in test checks the Sonic entries, layout, registration, focused reports,
stable repeated exports and unchanged program token. The edit test imports a
synthetic x86 fixture into a temporary project and reopens it after success
and forced failure. Set `GHIDRA_HEADLESS` to override the `analyzeHeadless` path.
