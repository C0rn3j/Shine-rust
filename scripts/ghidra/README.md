# Ghidra analysis tools

From `shine-rust/` on Linux, use the running project with scripting enabled
(`GHIDRA_MCP_ALLOW_SCRIPTS=1`). The helper uses `GHIDRA_MCP_URL` or
`http://127.0.0.1:8089`. Select `/ShineEng.dll` or `/RendOGL.dll` explicitly.
It checks the executable path, Ghidra hash and selected `Bin/` file. A Python
`Session` caches the disk hash until the file identity or open epoch changes.
The helper rejects mixed-revision reports and serializes Java launches from
this checkout because the bridge compiles both programs' scripts in one bundle.

```sh
out=$(mktemp -d)
python3 scripts/ghidra_mcp.py /ShineEng.dll audit "$out/boundaries.json"
python3 scripts/ghidra_mcp.py /ShineEng.dll validate "$out/annotations.json"
python3 scripts/ghidra_mcp.py /ShineEng.dll inventory "$out/analysis.json"
python3 scripts/ghidra_mcp.py /ShineEng.dll stale "$out/hits.json" OldFunction OldGlobal
python3 scripts/ghidra_mcp.py /ShineEng.dll decompile "$out/before" 1005fb90 10061ae0
python3 scripts/ghidra_mcp.py /ShineEng.dll decompile "$out/after" 1005fb90 10061ae0 --compare "$out/before"
```

Use fresh paths without spaces. Keep snapshots outside Git. The Java scripts
also run from Script Manager (category **Shine**) with file prompts. Verify
the program manually there. Headless arguments are a new JSON path followed
by any old names for `AuditStaleReferences`. Only the Python CLI runs Git grep.

| Report | Review |
|---|---|
| `audit` | Group `findings` by `reason`. Start with incoming flags, fallthrough and mixed returns. Check raw aligned words in non-executable blocks against actual callers and disassembly. Switch tables, padding, data and unwind entries can all generate candidates. `end_inclusive` bounds the scanned range or function; pointer hits give only a target. |
| `validate` | Group `findings` by `kind`. Review named functions, x86 stack cleanup, global types, overlapping labels and broken fields. Unknown calling conventions, varargs and custom storage skip the cleanup comparison. |
| `inventory` | Inspect `calls`, `class_records`, `code_pointers`, `vtable_candidates` and `typedefs`. Indirect calls retain their operands. Named tables stop at a code reference to another slot, another table label, a non-code pointer or 1024 slots. Verify extent and inheritance independently. Runtime-initialized records may lack static parent values. |
| `stale` | Review literal case-sensitive `hits` in Ghidra and tracked-file matches on stdout. One annotation can appear as both a function comment and a plate. Check addresses before renaming. |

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
and write are separate HTTP requests. Each apply submits one prototype or
one transactional variable batch. A prototype's function name is ignored.

Review the returned decompilation diff, callers and affected layouts before
saving through Ghidra and refreshing progress. If a timeout or subsequent
decompilation fails, inspect the live state before retrying. Use Ghidra Undo
for an unwanted applied change after confirming it is the latest transaction.
The helper never saves or rolls back another editor's changes.

```sh
python3 scripts/test-ghidra-mcp.py
SHINE_TEST_GHIDRA=1 python3 scripts/test-ghidra-mcp.py
python3 scripts/test-export-progress-mcp.py
python3 scripts/test-progress-report.py
```

The opt-in test checks the Sonic entries, layout, vtable slots, stable repeated
exports and unchanged program token. Editing tests use a mock transport.
