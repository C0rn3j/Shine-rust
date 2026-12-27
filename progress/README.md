# Ghidra and Rust progress tracking

## Public progress page

Run `python3 scripts/progress_page.py` from the repository root and open
`target/progress/progress.html`. Python 3.11+ is sufficient. The
[Pages workflow](../.github/workflows/progress.yaml) publishes the HTML,
the README summary `progress.svg` and `progress.json` after relevant pushes
to `main` or a manual run on `main`.
Select **Settings → Pages → Build and deployment → Source → GitHub Actions**
once in the repository.

The page reads function totals and review milestones from the exported CSVs
and Rust statuses directly from the manifests. `bash scripts/update_progress.sh`
leaves `demo.json` unchanged by default. To compare six 720p frames at each
of Low, Medium and High,
run `SHINE_CAPTURE_DEMO=1 bash scripts/update_progress.sh`.
See the [comparison prerequisites](../docs/DEMOS.md#requirements-and-command).
To refresh just the screenshots and page from a clean checkout:

```sh
python3 scripts/progress_page.py --capture
```

Commit `progress/demo.json` with the inventories. The capture runs in a
temporary directory. The README shows High native playback. The dashboard
shows each preset separately, including the requested graphics settings.
To reuse the output directory from `compare-demo.py --preset all --mode both --repeat`,
pass `--record path/to/comparison-720p --revision FULL_CAPTURE_COMMIT` instead.
Only settings and numeric measurements are published. Exact match counts
pixels with all three RGB channels unchanged. Similarity normalizes the
mean absolute RGB error to a percentage. Both average the sampled frames
equally; neither estimates how much of the game is complete.

GitHub Actions only reads the committed measurements and inventories. It
doesn't launch the game, download assets or upload screenshots.

`startup-first-use.txt` and `startup-observed.csv` preserve the incomplete
startup trace and its conservative review ledger; see `../docs/STARTUP-RE.md` for
coverage limitations. This is separate from implementation status below.

Ghidra remains authoritative for analysis, names, function comments and
structure definitions. `shineeng.json`, `opengl.json`, `d3d8.json`,
`shinemap_v50.json`, `shinemap_v51.json` and `shineradiant.json` track Rust
progress on the engine, OpenGL renderer, Direct3D 8 renderer, both map
compilers and the map editor.
The [Direct3D 8 renderer inventory](RendD3D8.csv), [Direct3D 8 review ledger](RendD3D8-re.csv),
[v50 compiler inventory](ShineMap_v50.csv), [v50 review ledger](ShineMap_v50-re.csv),
[v51 compiler inventory](ShineMap_v51.csv), [v51 review ledger](ShineMap_v51-re.csv),
[editor inventory](ShineRadiant.csv) and [editor review ledger](ShineRadiant-re.csv)
record static analysis even when a Rust manifest is empty. The page shows
all six programs; the SVG's DLL metric covers the engine and renderers.
The inventory uses Ghidra's `getFunctions(true)`. The first ShineMap export
contains 826 functions; Ghidra's total of 934 includes 108 external entries.
We do **not** overwrite Ghidra comments with statuses: the
separate manifest avoids stale duplicate state and preserves analysis comments.
Entries are keyed by executable SHA-256 and function RVA, not the current name.

## Export the open program

Run `scripts/update_progress.sh` from any directory to export the engine and
renderer DLLs (`/ShineEng.dll`, `/RendOGL.dll`, `/RendD3D8.dll`),
`/ShineMap_v50.exe` (baseline `../Shine-archive/tools/ShineTools_extracted/ShineMap.exe`),
`/ShineMap_v51.exe` (baseline `../Bin/srad/ShineRadiant/ShineMap.exe`) and
`/ShineRadiant.exe` (baseline `../Bin/srad/ShineRadiant/ShineRadiant.exe`) and
regenerate the reports. It prefers the running Ghidra MCP server at
`http://127.0.0.1:8089` (override with `GHIDRA_MCP_URL`), and requires that
server to permit script execution via `GHIDRA_MCP_ALLOW_SCRIPTS=1`. It verifies
the project programs' recorded paths and hashes before exporting; the report
also checks the selected binaries' hashes. It reads the server's open program state,
including unsaved changes. The MCP server may copy the Java script into its
Ghidra script directory when executing an absolute path.

`ShineMap_v50` reports and `shinemap_v50.json` cover the v50 baseline;
`ShineMap_v51` reports and `shinemap_v51.json` cover the v51 ShineRadiant
compiler. Both executables share a basename (`ShineMap.exe`), so exports and
reports are keyed by Ghidra project path stem and executable SHA-256.

If the MCP connection is refused, the script falls back to the read-only
`analyzeHeadless` commands below; the Ghidra project must not be locked by
another process. Other MCP errors stop the script rather than silently falling
back against a potentially locked project. CSV files are overwritten in
`progress/` by default; `PROGRESS_OUTPUT_DIR` and `PROGRESS_JSON_DIR` can
redirect versioned inventories and the temporary Rust progress JSON summaries,
respectively, to existing directories.

## Analysis inventories

`scripts/update_progress.sh` also runs `ExportAnalysis.java`, the signature
checks in `ValidateAnnotations.java` and the full `AuditFunctionBoundaries.java`
scan for each program. This includes decompilation and can take several minutes.
The helper checks the change token across each program's snapshots. To inspect
raw findings separately, use the [Ghidra helper](../scripts/ghidra/README.md).
The following files use hex virtual addresses and RVAs without `0x`, and
decimal byte sizes and offsets. These are static observations and review
candidates. They do not affect Rust progress statistics.

| Suffix | Contents |
|---|---|
| `-vtables.csv` | Named candidate tables, byte offsets, slot addresses, targets, signatures and thunk flags. Extents are heuristic. |
| `-classes.csv` | Typed nodes and factories plus decoded ShineEng registration sites and parent addresses. Static zero words may be populated at runtime. RendOGL currently has no matching records. |
| `-callbacks.csv` | Defined code pointers and aligned words in readable non-executable sections pointing into executable memory. Includes potential callbacks, vtable slots, jump-table labels and false positives. A blank function means no entry at that target. |
| `-typedefs.csv` | Alias path, target and width. Pointer aliases include pointee, signed component offset where set, and JSON `uses` for stored parameters and locals (function VA/RVA, name, kind and storage). An empty offset means no explicit adjustment. |
| `-function-quality.csv` | One row per function. `issues` combines signature, entry, decompiler and access findings; `dependencies` lists decompiler hints. `decompiled` indicates whether C was produced. Empty findings do not establish correctness. |
| `-annotations.csv` | Sorted, deduplicated `kind,key,detail` evidence. The key is a function or data address, type path or field identifier. Used as the baseline for new and resolved findings. |
| `-re.csv` | Function review priorities, inferred roles, stack-slot evidence and independent RE milestones. |
| `-callgraph.json` | Program identity and one row per call instruction. `caller` identifies the entry; `va` identifies the site. `direct` has a target. `indirect` retains the operand and any Ghidra call references, including external symbols. `virtual` has statically reviewed receiver-specific targets. Tail jumps are excluded. |

Maintain [verified-virtual-calls.csv](verified-virtual-calls.csv) by hand after
checking the receiver and slot dispatch. The renderer checks each listed
site, operand offset and table target and rejects stale evidence. A reviewed
target list need not exhaust all possible receivers. The inventories omit
decompiled bodies and transient decompiler variables. For example, search
`ShineEng-typedefs.csv` for `directionZ` to find its stored component offset
of 36; `ADJ()` itself is generated when Ghidra decompiles the function.

## Annotation review

The normal refresh compares each program with its committed inventories at `HEAD`.
If the revision has no exports for a program, its first report establishes a baseline.
Use an explicit baseline to review a branch, or supply additional old names:

```sh
review=$(mktemp -d)
PROGRESS_JSON_DIR="$review" bash scripts/update_progress.sh --base HEAD --old PreviousLocal
```

`--base` also accepts a Git commit or tag (`PROGRESS_BASE_REF` environment
default). Each `<DLL>-annotation-review.json` records that commit, totals,
`new` and `resolved` findings, `layout` changes, `old_names` and `stale`
locations. A changed detail resolves the old finding and adds the new one.
If the base lacks an annotation CSV, `initial_baseline` is true and the
current findings establish the backlog. Layout and stale checks still run.
`--fail-on-new` returns 1 for any new finding, layout change or stale match.
This still writes the reports. Review legitimate changes before staging.

The comparison matches functions and globals by address, structures and
enums by path, and named fields by name. It checks sizes, alignment, packing,
byte/bit offsets, lengths, added and removed fields, unnamed components and
field type changes. Removed or changed function,
global, structure, field and enum names trigger a case-sensitive identifier
search across all program snapshots and repository text, including
non-ignored untracked files. Generated inventories are excluded from the
repository search. Use repeatable `--old` for parameters, locals and names
outside these inventories. Shared names and historical text need manual
review. Inferred hits appear in the originating DLL's report; `program` on
each Ghidra hit identifies the DLL containing the reference. Explicit `--old`
names are checked in each DLL's own report. Only the current snapshot and comparison reports contain search
data; the temporary full annotation text is deleted with the working directory.

`downstream` lists changed structure and typedef paths, dependent fields,
global addresses, affected functions with reasons, and known caller sites.
Embedded structures and arrays propagate layout changes transitively. A
pointer field is listed for review without assuming the owner's size changed.
Function checks include changed return types, parameters (including names),
calling conventions and recorded uses of affected pointer aliases. Call sites
come from the current snapshot: direct calls, Ghidra call references and
reviewed virtual targets. Unresolved dispatch, removed call sites, arbitrary
local types and untyped accesses can be absent. These dependencies help
prioritize review; they do not independently trigger `--fail-on-new`.

The [Ghidra checks](../scripts/ghidra/README.md) are read-only. Exports do
not rewrite Ghidra comments or apply renames.

## Function review and RE milestones

`bash scripts/update_progress.sh` prints counts and regenerates `<DLL>-re.csv`.
Filter `priority` for `high` first: decompilation failures, flag-dependent
entries, fallthrough, mixed returns, comment contradictions or the combination
of absent references and unexplained register/stack dependencies. `context`
groups recognized roles with only signature, dependency or warning hints.
`review` covers other findings and slot evidence. `none` means no flagged
issues. Priorities never suppress warnings or change strict regression checks.

`category` uses names and Ghidra thunk metadata. Catch and unwind names must
match the entry address. Runtime imports, stack probes, arithmetic and CRT
helpers, exception handlers, exit registrations and thunks have separate
categories. A role is a hypothesis; even a compiler-generated catch block
can contain application logic. `unclassified` leaves the role open.

`slot_reuse=documented` quotes an explicit hint in a function or entry
comment. `candidate` means distinct decompiler symbols share a stack start.
`slot_evidence` preserves both sources, including byte offsets relative to
the entry stack pointer. Check lifetimes and instructions before retyping.
Merged symbols and partial overlaps may escape detection.

Edit [re-evidence.csv](re-evidence.csv) by hand. Use the exact program stem,
eight-digit VA, qualified name and **one** milestone per row. Cite the
specific observation, annotation, document or runtime trace. The eight
columns are independent:

| Milestone | Evidence to record |
|---|---|
| `identified` | Evidence connecting the entry to a particular purpose. A descriptive name alone earns `named`. |
| `boundary_verified` | Entry, extent, incoming edges and surrounding instructions checked. |
| `abi_verified` | Calling convention, argument storage and cleanup checked against callers. |
| `parameters_typed` | Parameter declarations with supporting usage. |
| `return_verified` | Return storage and meaning agree with the prototype. |
| `locals_annotated` | Specific annotated variables and their roles. |
| `behavior_understood` | Static explanation of the function with limitations. |
| `runtime_verified` | Reproducible runtime evidence for the original function. |

`verified` records an explicit evidence row. `unknown` means evidence has
not been recorded. Address-only catch/unwind names do not earn `named`.
Removed or renamed entries lose mismatched claims and produce
`stale-re-evidence`. Review claims manually when a signature or body changes
at the same address and name. These milestones never affect Rust progress.

## Manual inventory export

In Ghidra CodeBrowser, open the annotated `ShineEng.dll`, `RendOGL.dll` or `ShineMap.exe`.
In **Window → Script
Manager**, add the `shine-rust/scripts` directory to the script directories,
refresh the list, and run `ExportProgressInventory.java`. Select a **new**
output file, e.g. `/tmp/opencode/shine-inventory.json`. The script reads the
currently open program, including unsaved edits; it does not change it. It
refuses to overwrite a file. The export includes all functions returned by
Ghidra's program function iterator (not the separate external-functions
inventory), plus all structure types, defined fields and bit-field metadata.
Function-level comments and pre-comments at function entry points are included;
other instruction/decompiler comments, other data types, and decompiled bodies
are not included.

Alternatively, after saving and closing the Ghidra project, run a read-only
headless export of the **existing** project (do not import a new DLL, which
would lose the existing annotations):

```sh
/opt/ghidra/support/analyzeHeadless '/home/c0rn3j/_MOUNT_AI/HTT' \
  'Hired team trial gold' -process ShineEng.dll -noanalysis -readOnly \
  -scriptPath "/home/c0rn3j/_MOUNT_AI/HTT/shine-rust/scripts" \
  -postScript ExportProgressInventory.java /tmp/ShineEng-inventory.json
```

```sh
/opt/ghidra/support/analyzeHeadless '/home/c0rn3j/_MOUNT_AI/HTT' \
  'Hired team trial gold' -process RendOGL.dll -noanalysis -readOnly \
  -scriptPath "/home/c0rn3j/_MOUNT_AI/HTT/shine-rust/scripts" \
  -postScript ExportProgressInventory.java /tmp/RendOGL-inventory.json
```

A project open in the GUI may be locked; use the GUI method instead.
Do not rely on a filesystem copy of an open project to
contain unsaved edits or to be a consistent snapshot.

## Generate a report

```sh
python /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/scripts/progress-report.py /tmp/ShineEng-inventory.json \
  --dll /home/c0rn3j/_MOUNT_AI/HTT/Bin/ShineEng.dll \
  --json /tmp/ShineEng-progress.json \
  --csv /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/progress/ShineEng.csv \
  --structs-csv /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/progress/ShineEng-structs.csv
```

```sh
python /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/scripts/progress-report.py /tmp/RendOGL-inventory.json \
  --dll /home/c0rn3j/_MOUNT_AI/HTT/Bin/RendOGL.dll \
  --json /tmp/RendOGL-progress.json \
  --csv /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/progress/RendOGL.csv \
  --structs-csv /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/progress/RendOGL-structs.csv
```

The summary is printed to the terminal. JSON includes the exported structs and
fields as well as per-function details; `--csv` writes a compact function table
with a `comment` column combining the function and entry pre-comments. In that
column, backslashes, carriage returns and newlines are escaped as `\\`, `\r`
and `\n`, respectively, to keep comments on one physical line; the JSON report
retains the original text. `--structs-csv` writes one row per struct with
fields encoded as JSON.
Report output files are overwritten if they exist; the Ghidra inventory export
requires a new path. The DLL argument verifies its actual SHA-256; the
inventory hash must always match the manifest even without that argument.

## Maintaining the manifest

When adding or changing a replacement, update the matching manifest in the
same commit: `shineeng.json` for `ShineEng.dll`, `opengl.json` for
`RendOGL.dll`, `d3d8.json` for `RendD3D8.dll`, `shinemap_v50.json` for
`/ShineMap_v50.exe`, `shinemap_v51.json` for `/ShineMap_v51.exe` and
`shineradiant.json` for `/ShineRadiant.exe`. The report selects the manifest automatically by inventory
SHA-256, or accepts an explicit `--manifest`. Unknown or ambiguous hashes
fail rather than selecting by name. Export and report each program separately;
the manifest is maintained manually and is not the generated inventory.
For example:

```sh
python3 scripts/progress-report.py /tmp/opengl-inventory.json \
  --dll ../Bin/RendOGL.dll --json /tmp/opengl-progress.json
```

In the GUI export the renderer to a new `/tmp/opengl-inventory.json`, or use
the headless example above with `-process RendOGL.dll` and a new output path
after saving and closing the project.

Use a lowercase hexadecimal RVA relative to the selected image base. Keep
function entries sorted by numeric RVA and JSON object keys unique at every
level; the tracker tests check all three manifests.
Each mapped function records independent axes:

* `implementation`: `candidate`, `fully_implemented`, `guard_only`, or
  `intentional_bypass`. A candidate has Rust code but equivalence is not proven.
* `verification`: `unverified`, `oracle_sampled`, `guard_tested`, or
  `installation_tested`. These are descriptions of evidence, not guarantees.
* `deployment`: `test_only`, `native_scaffold`, `partial_call_sites`, `vtable_slots`,
  `in_function_guard`, or `fully_replaced`. Include each replaced vtable entry
  RVA in `vtable_slots`; this does not imply direct calls were replaced.
  `native_scaffold` means used by incomplete native startup, not installed
  into the Windows DLL and not necessarily equivalent to the original.
  Include every redirected `call_sites` RVA for a partial
  call-site deployment and the default-on environment `switch` if applicable.

Every function entry requires `rust` and `evidence` references. References use
project-relative paths, optionally `path::function_name`. The report checks
that paths and named Rust/Python function definitions exist, but **does not**
prove that a hook, test, or behavior still works. Record limitations in `notes`.
Do not label a candidate fully replaced merely because one call site is hooked:
original calls and runtime guard/fallbacks can still exist.

Structs are keyed by Ghidra type path in the `structs` manifest object; each
can include a `status`, `rust`, `evidence`, and notes. There are no seeded
Rust struct mappings yet. The OpenGL manifest records the extension logging
guard, not a GLSL replacement: portable tokenizer tests do not establish that
the bridge or in-game renderer works. All unrecorded function and struct entries are
`unknown`, not proof of missing implementations. The initial function mappings
are a conservative seed, not a completed audit of all Rust code.

The summary includes library code and thunks, so its function counts are not
a percentage of game features, behavior coverage, or the engine port. Changing
Ghidra analysis can also change the inventory and denominator. Mapped entries
missing from the inventory, duplicate RVAs, missing source references and
hash mismatches fail the report rather than silently dropping data. The report
does not check whether every possible hook or struct mapping has been recorded.

Run tracker tests with `python3 scripts/test-progress-report.py`.
Run MCP export selection tests with `python3 scripts/test-export-progress-mcp.py`.
