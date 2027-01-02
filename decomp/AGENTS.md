# Matching C++ decompilation

These instructions apply inside `decomp/`. Follow [the repository guide](../AGENTS.md)
for binary verification, Ghidra, validation and commits. The Rust port's latitude
to change implementation details stops here. Reconstruct VC6-compatible C++
that reproduces the original x86 instructions, including observable quirks and
bugs. Keep fixes and modernization in the separate port. Genuinely
assembly-origin routines verified by binary or Rich-header evidence may be
reconstructed as `.asm` units assembled with bundled MASM 6.15
(`tools/msvc6.4/Bin/ml.exe`), never as a substitute for C++ code.

## Establish a baseline

- Read [README.md](README.md) for setup. Use the relevant `config/*_symbols.json`
  for the binary, SHA-256, translation unit, compiler, flags and function ranges.
  Verify the binary before analysis. Check the current source and working tree
  for concurrent edits. Treat published progress as a snapshot.
- Run these commands from `decomp/` before changing code and again before
  integration. Save the first report outside the tree for per-function comparison.

  ```sh
  python3 scripts/build.py --target <Target>
  python3 scripts/diff_func.py --target <Target> --only-diffs
  ```

- [`scripts/build.py`](scripts/build.py) pre-warms `wineserver` safely with
  file-backed logs, batches `.cpp` units via `@batch.rsp` and `/Fo<dir>\`
  (`--batch-size`, default `32`) across parallel workers (`--jobs` / `-j`),
  assembles `.asm` units individually via `ml.exe` (`/nologo /c /coff /Cx`), and
  skips unchanged units using recursive local `#include`/`include` `.stamp.json`
  fingerprints. Pass `--force` / `-f` for a full rebuild, or `--no-warm` to
  disable `wineserver` pre-warming.
- Use `--build-dir <dir>` or the `DECOMP_BUILD_DIR` environment variable to
  redirect `.obj` and `.stamp.json` outputs. Both are honored by `build.py`,
  `diff_func.py`, `verify_shineeng.py`, `link_shineeng.py`, and (via
  `diff_func.obj_path_for`) by `verify_rendogl.py` and `link_rendogl.py`.
- Stop on build failure. An old object can still produce a plausible report.
  If Wine, the compiler or the target is missing, identify the blocker and
  label any proposed changes unverified.

## Match one function at a time

1. Identify the target by DLL, VA and translation unit. Check boundaries,
   callers, return registers and stack cleanup against the original instructions.
   Use Ghidra's C as a hypothesis. Verify field widths, signedness, packing,
   `this` adjustments and vtable slots before changing shared declarations.
2. Start with the unit's configured compiler and flags. Preserve VC6 idioms,
   expression order, literal precision and temporary lifetimes. Check x87 stack
   order and spills before rewriting floating-point expressions.
3. During iteration, either rebuild the affected unit and diff:

   ```sh
   python3 scripts/build.py --target <Target> --unit <stem>
   python3 scripts/diff_func.py --target <Target> --unit <stem> --summary
   ```

   `diff_func.py` also accepts `--unit` (repeatable or comma-separated stems/paths;
   cannot be combined with `--write-progress`) and `--summary` / `-s` (implies
   `--only-diffs` and suppresses clean unit headers).

   To compile one translation unit across one or more targets (auto-pairing
   `ShineMap_v50` → `ShineMap_v51` and inferring compiler/flags) and score
   every function in the `.obj` without writing inline scripts, use
   [`scripts/score_unit.py`](scripts/score_unit.py):

   ```sh
   python3 scripts/score_unit.py src/ShineMap_v50/tjunction.cpp \
     --targets ShineMap_v50,ShineMap_v51 --unmatched-only --diff
   ```

   Key flags: `--list-obj` (sizes without VA lookup), `--map [TARGET:]SYM=0xVA[..0xEND]`,
   `--source-for TARGET=PATH`, `--extra-flags "/GX"`, `--func <substr>`,
   `--diff [name]` (suppresses `[UNMAP]` rows when naming a function without `--func`),
   `--diff-mode {raw,stack,struct}`, `--max-hunks N`, `--json`. Both
   `score_unit.py` and `register_sym.py` also read inline source comments of
   the form `// @va [sym=<sym>] [name=<csv_name>] v50=0xVA[..0xEND] v51=0xVA[..0xEND]`
   (following 1 level of local `#include "..."` wrappers, with `v50`/`v51`
   aliases for `ShineMap_v50`/`ShineMap_v51`).

   To query unmapped functions or register strictly verified `100.0%` matches
   without reading large `config/*_symbols.json` files, use
   [`scripts/register_sym.py`](scripts/register_sym.py):

   ```sh
   python3 scripts/register_sym.py --unmapped --target ShineMap_v50 \
     --range 0x451040..0x452800 --pair ShineMap_v51 --limit 20
   python3 scripts/register_sym.py --target ShineMap_v50 \
     --unit src/ShineMap_v50/tjunction.cpp --all-matched --dry-run
   ```

   `register_sym.py` also accepts repeatable `--map [TARGET:]SYM=0xVA[..0xEND]`
   so C++ ctors/dtors/overloads can be batch-registered with `--all-matched`.

   To query the existing `.cache/ghidra/` `.c` decompile cache (stripping
   warning boilerplate, pairing v50/v51 with address-normalized diffs, or
   resolving PE string literals) or grab a narrow disassembly window without
   full-file reads, use
   [`scripts/inspect_ghidra.py`](scripts/inspect_ghidra.py):

   ```sh
   python3 scripts/inspect_ghidra.py --target ShineMap_v50 --range 0x451040..0x451400 --list --pair ShineMap_v51
   python3 scripts/inspect_ghidra.py --target ShineMap_v50 --va 0x451040 --pair ShineMap_v51 --strings
   python3 scripts/inspect_ghidra.py --target ShineMap_v50 --strings-range 0x467830..0x467fb0
   python3 scripts/inspect_ghidra.py --target ShineMap_v50 --va 0x42cc10 --disasm --around +0x40 --window 12
   ```

   Pass `--exact-pair` to disable hex address suffix normalization (`DAT_*`,
   `FUN_*`, `LAB_*`, `s_*_<VA>`) in `--pair` diffs.

   Or iterate on one or more standalone candidates with
   [`scripts/try_match.py`](scripts/try_match.py):

   ```sh
   python3 scripts/try_match.py candidate1.cpp candidate2.cpp \
     --target ShineEng --va 0x100c26d0 --end-va 0x100c2e05 \
     --diff --facs out.cod
   ```

   `try_match.py` compiles 1..N candidates in parallel VC6 batches, resolves VAs
   and sizes from `config/<target>_symbols.json` or the next non-`Catch@`
   function boundary in `progress/<target>-function-quality.csv` (minus trailing
   `0x90` pad bytes, warning when an explicit `--end-va` disagrees), builds a
   runtime symlink overlay over live headers when `-I` is passed so quoted
   `#include "..."` sees overrides transitively, classifies relocation-masked
   instruction diffs (`stack-slot` with slot-remap summary, `reg-alloc`,
   `scheduling`, `imm-or-disp`, `codegen`), prints compiler diagnostic lines
   for any `ERR` row, runs all drafts in `src/<target>/wip/manifest.json` via
   `--wip` (`--check-regression`, `--primary-only`), and emits filtered VC6
   `/FAcs` source-annotated assembly and stack-frame listings (`--facs`,
   `--facs-func`). It can also be imported directly (`eval_variants`,
   `run_wip_manifest`, `resolve_target`, `classify_diff`, `emit_facs`).
   For large variant sweeps sharing an identical preamble through a common
   header, pass `--pch-stop <header>` (opt-in `pch_stop` argument to
   `eval_variants`) to build a VC6 `/Yc`+`/Yu` precompiled header once per
   include-dir group; leave it off when varying anything before that `#include`
   or compiling only 1–2 candidates. `try_match.py` defaults `-j`/`--jobs` to
   `os.cpu_count() or 1` (`DEFAULT_JOBS`) to saturate available CPU cores across
   parallel VC6 batches, and defaults `--runner` (`DECOMP_RUNNER`) to `auto` —
   preferring installed `wibo` over `wine` (eliminating `wineserver` IPC
   contention) while capping `/Yu` PCH batches at `WIBO_MAX_PCH_BATCH = 8`.
   `wibo 1.3.0` can fail even at eight files and crash at 21 or more files per
   batch (`decompals/wibo#186`). Missing `/Yu` objects get one individual retry
   under wibo. Pass `--runner wine` or `--runner wibo` to override.
   `diff_func.parse_obj_functions` uses a pure-Python COFF `.obj` parser
   (verified 345/345 identical to `objdump`), eliminating the serial per-object
   `objdump` scoring bottleneck.

   For unattended local search across combinations of clean C++ constructs
   (loop forms, operand/statement ordering, helper inlining, expression
   factoring, `#pragma inline_depth`), use
   [`scripts/auto_search.py`](scripts/auto_search.py):

   ```sh
   python3 scripts/auto_search.py --list
   python3 scripts/auto_search.py --help
   ```

   `auto_search.py` reads target metadata from `src/ShineEng/wip/manifest.json`,
   warms Wine once (no-op under `wibo`), caches the `/Yc` PCH once per run in a
   temporary `pch_cache_dir` reused across waves (auto-sizing `pop_size` and
   capping `/Yu` batch size at `16` under `wibo`), drives
   `try_match.eval_variants(..., jobs=os.cpu_count(), pch_stop=...,
   pch_cache_dir=..., runner=...)`, asserts strict PCH prefix equality (emitting
   `#pragma inline_depth(...)` strictly after the stop header), deduplicates
   candidates by SHA-256, runs `--mode hybrid` by default (1-axis + sampled
   2-axis scan, then diverse beam-guided evolutionary search; `--mode grid`,
   `--mode evolve`, and `--mode exhaustive` are also available), and saves
   `state.json`, `improvements.jsonl`, and `best_<N>diffs_<L>B.cpp` /
   `EXACT_0diffs.cpp` under gitignored `build/auto_search/<target>/` for safe
   `Ctrl-C` and `--resume`. For functions without a hardcoded profile (including
   the remaining `ShineEng` WIPs without profiles and `RendOGL` targets), pass
   `--template <file>` containing `/*@AXES {...} @*/` or inline
   `/*@axis: a | b @*/` definitions along with `--dll-target`, `--va`,
   `--end-va`, `--func`, `--symbol`, `--flags`, `--include-dir`, `--diff-best [N]`,
   and `--quiet` to run PCH-accelerated sweeps without one-off scripts.
   Keep profile axes to realistic clean C++ transformations (no `volatile`
   hacks), and remove a profile from `PROFILES` when its WIP entry is matched
   and removed from `manifest.json`.

   For a bounded VC6 SP4 `/O2 /G5 /GX /EHc-` cross-jump experiment, use
   [`scripts/vc6_experiment.py`](scripts/vc6_experiment.py) with GDB and wibo:

   ```sh
   python3 scripts/vc6_experiment.py run scripts/fixtures/ideal_bot_ledge_drop_wip.cpp \
     --ledge --va 0x100daad0 --branch 0x69e --min-tuples 1000 --label 905 --out build/ledge-test
   python3 scripts/vc6_experiment.py compare build/ledge-test/0.jsonl build/ledge-test/1.jsonl --limit 3
   ```

   `run` accepts source paths or `auto_search.py` templates (omit `--ledge`
   for generic templates). Case 0 uses the first file's default choices. Use
   a new output directory. `--max-cases` bounds expansion (default 256).
   The runner deduplicates source text, retries failed batches individually,
   groups identical bodies by code bytes and relocation targets, and traces
   the baseline plus `--top` distinct alternatives (default 3). Fewer masked
   differences take priority; `--branch` favors the original local jump at
   that fixed offset among remaining candidates. `ranking.json` records errors,
   duplicates, ranks, outcomes and full decision changes. Improved sources are
   saved even outside the shortlist. Verify masked matches independently.

   `compare` accepts ordinary `vc6_trace.py` merge logs too. It compares
   function ordinal, label, candidate tuple and occurrence; changes in tuple
   numbering can appear as additions/removals. `--label` filters the report,
   `--limit` caps printed changes per alternative. Use [the SP4 tracing notes](MSVC6-BEHAVIOR.md)
   for tuple replay and watchpoints.

   For functions dominated by stack-slot or register-allocation cascades, use
   structural scoring/diffing and the `/FAcs` stack-slot comparator:

   - `try_match.py --score-mode {raw,stack,struct}` and
     `--diff-mode {raw,stack,struct}` (plus `auto_search.py --score-mode`)
     mask original PE `HIGHLOW` / `call rel32` / tail `jmp rel32` / `fs:0x0`
     relocations independently of instruction offsets and align streams ignoring
     stack displacements, branch targets, and (in `struct` mode) GP register
     choices while keeping struct offsets, constants, and `esp` intact.
   - `scripts/stack_slots.py` (or `try_match.py --stack-report [--all-slots]`)
     maps aligned compiled `[ebp-XX]` / `[esp+XX]` stack slots and their VC6
     `/FAcs` C++ local/temporary names (`$T...`, member offsets) against the
     original binary's slot layout, reporting `PERM`/`SPLIT`/`MERGE`/`ONLY_COMP`/`ONLY_ORIG`,
     reference counts, live spans, and `sort_stack_slots_by_density` ratios.
4. Locate the first meaningful instruction difference. A changed instruction
   length can shift every later byte. Test one source hypothesis at a time;
   track attempted variants and their effects in temporary notes. If stalled,
   revisit the ABI, data layout and compiler evidence before further edits.
5. Never force a match with embedded bytes, artificial padding, hand-written
   assembly substitutes for C++, broader masks or shortened ranges. Require
   independent evidence for changes to boundaries, flags or matcher logic.

### Reproducing harness results

Standalone draft scores depend on exact translation-unit context, not just the
function body:

- **Compiler flags:** `try_match.py --flags` **replaces** defaults
  (`/nologo /c /O2 /G5 /GX`); always pass the full flag string. `/GX` vs
  `/GX /EHc-` alters EH state and codegen substantially (for example,
  `ai_walk_targets_wip.cpp` uses `/GX` without `/EHc-`, while
  `ai_other_deviation_wip.cpp` and `ai_rl_deviation_wip.cpp` require
  `/GX /EHc-`).
- **Preceding TU helpers and pragmas:** Earlier inline/helper definitions and
  compiler pragmas affect register allocation, stack layout, and inlining (for
  example, `FpoContext0` in `ai_other_deviation_wip.cpp` or TU-level
  `#pragma inline_depth(...)`). Keep required
  context helpers in the draft file and document them in the manifest notes.
- **Header overrides:** Quoted `#include "..."` resolves relative to the
  including header's directory before `/I`. `try_match.py -I <dir>` builds a
  runtime symlink overlay combining live `src/<target>` and `include/` headers
  with the override directories layered on top, so store only modified override
  headers in `wip/include/` (never snapshot the full live header tree).
- **End-VA boundaries and relocation-masked scoring:** `try_match.py` strips
  trailing `0x90` NOP padding from compiled function bodies and scores
  relocation-masked bytes rather than raw linked bytes. Omit `--end-va` to
  auto-resolve from `config/<target>_symbols.json` or the next non-`Catch@`
  function boundary minus trailing `0x90` pad bytes; inspect stderr warnings
  whenever an explicit `--end-va` differs or includes NOP padding.
- **Manifest regression check:** Store each draft's `va`, `end_va`, `flags`,
  `include_dirs`, `symbol`, and `baseline_diffs` in
  `src/<target>/wip/manifest.json` and run:

  ```sh
  python3 scripts/try_match.py --wip --check-regression
  ```

## Park unfinished drafts in `wip/`

Every target (`ShineEng`, `RendOGL`, and any future DLL) keeps unfinished
scratch drafts in `src/<target>/wip/`, never loose in `src/<target>/` (which
`build.py` compiles and `diff_func.py` scores) and never in `/tmp` (lost work).

- **When to park:** a draft that compiles but plateaus below 100% after a few
  focused iterations, or work interrupted before a milestone commit. Matched
  functions move to a real unit in `src/<target>/`; abandoned ideas with no
  value are deleted.
- **Layout:** one draft per file named `<stem>_wip.cpp`, self-contained with
  the TU context it needs (local helper structs, derived classes, externs,
  pragmas). Put only modified override headers in `src/<target>/wip/include/`
  and list them in `include_dirs`.
- **Manifest:** register each draft in `src/<target>/wip/manifest.json`
  (`{"target": "<Target>", "entries": [...]}`). Each entry records `source`,
  `name`, `va`, `end_va`, the full `flags` list, mangled `symbol`, `primary`,
  verified `baseline_diffs` (as reported by `try_match.py`), optional
  `include_dirs`, and `notes` (size, match %, nature of remaining diff, and
  variants already tried so nobody repeats them).
- **Check before committing** any change to shared headers or a draft:

  ```sh
  python3 scripts/try_match.py --target <Target> --wip --check-regression
  ```

  A draft whose diff count rises is a regression; fix it or update
  `baseline_diffs` only with a stated reason. Lower the baseline when a draft
  improves.
- **Promotion:** when a draft reaches `100.0%` MATCH at exact size, move it to
  `src/<target>/<stem>.cpp`, register it in `config/<target>_symbols.json`
  (plus literals/verifier addresses as needed), remove its manifest entry and
  any `auto_search.py` profile, and commit them together.
- Commit `wip/` drafts and the manifest alongside milestones; they are part of
  the tree, not throwaway files.

## Coordinate parallel work

For multi-unit requests, delegate independent units when subagents are available.
Keep small tasks local. Give each worker its DLL, VAs, source path, baseline
and allowed files. One worker owns each translation unit. Use independent
read-only review for stubborn mismatches; supply both instruction listings
and ask for the first divergence and a testable explanation.

The coordinator owns shared headers, configuration, live Ghidra edits,
`progress.json` and commits. Workers propose shared changes to the coordinator.
Use `--build-dir <dir>` or `DECOMP_BUILD_DIR` to isolate `.obj`/`.stamp.json`
outputs without copying `scripts/` or headers, isolate `WINEPREFIX` when running
independent concurrent Wine servers, and scope all commands with
`--target <Target>` so concurrent work on sibling DLLs is never disturbed.
Never call `subprocess.run(..., capture_output=True)` on Wine processes;
redirect stdout and stderr to a regular file so background `winedevice.exe`
cannot hold pipes open. Workers report changed files, match deltas, failed
hypotheses and unresolved issues.

## Accept and record results

- Rebuild the target after integration (`python3 scripts/build.py --target <Target>`;
  add `--force` when testing toolchain or flag changes). Compare individual
  functions with the baseline, including other users of changed headers.
  Preserve existing matches; investigate any regressions even when aggregate
  coverage improves.
- Distinguish raw byte equality from relocation-masked matches. Check masked
  operands against the intended symbols and addends. A masked match alone
  cannot establish the linked addresses or uniquely recover the original source.
- Run the target verifier and independent PE linker:
  - **Operand & relocation verification**:
    `python3 scripts/verify_shineeng.py` / `python3 scripts/verify_rendogl.py`
    (checks resolved operands, pooled literals, EH/SEH records, initialized
    data, exports, CRT initializer order and PE `HIGHLOW` sites).
  - **Independent PE linking**:
    `python3 scripts/link_shineeng.py --partial [--gaps <path>]` /
    `python3 scripts/link_rendogl.py --partial` (generates assigned image bytes
    without reading the reference DLL, then compares bytes and `HIGHLOW` sites;
    omit `--partial` and pass `--output` only for whole-file 1:1 parity). For
    `ShineEng`, `tools/shineeng-crt/msvcrt.lib` supplies the VC98 CRT helpers
    and sentinels.
- When editing `decomp/scripts/*.py`, run the relevant `scripts/test-*.py`
  suites (`test-build.py`, `test-try-match.py`, `test-verify-shineeng.py`,
  `test-link-shineeng.py`, `test-verify-rendogl.py`, `test-link-rendogl.py`).
- After a verified milestone, run
  `python3 scripts/diff_func.py --target <Target> --write-progress --only-diffs`
  to update only your target's entry in `progress.json` without overwriting
  concurrent sibling targets (omit `--target` only when intentionally
  refreshing all targets). Review `git diff decomp/progress.json` for
  unrelated changes, never hand-edit match counts, and commit only the reviewed
  milestone files.

## Keep context lean

- Start sessions with [MSVC6-QUICKREF.md](MSVC6-QUICKREF.md) (~6 KB); grep or
  slice [MSVC6-BEHAVIOR.md](MSVC6-BEHAVIOR.md) only when diagnosing a specific
  diff class instead of reading the full file upfront.
- Avoid reading `README.md`, `progress.json`, or `config/*_symbols.json` in
  full. Use `diff_func.py --summary`, `register_sym.py --unmapped`, and
  `score_unit.py` instead.
- Use `inspect_ghidra.py --pair` (address-normalized by default; `--strings` /
  `--strings-range` for PE literals) over `.cache/ghidra/` for dual-version
  targets (`ShineMap_v50`/`v51`), and `--disasm --around +0xXX --window N` for
  narrow instruction windows instead of full `objdump` listings.
- Check sibling targets (`src/ShineEng/`, `src/RendOGL/`) before decompiling
  shared engine classes, and prefer `git diff -U0 decomp/progress.json | grep -E
  '^[+-]\s*"(name|source)":'` (plus `diff_func.py --write-progress`'s delta
  line) instead of dumping the full `progress.json` diff.
- Cap manual micro-tuning at ~3–4 iterations per function: switch to
  `auto_search.py --template` for `<25`-diff tweaks, or park the draft in
  `wip/` and move on.
- Isolate independent translation units in subagents (with `--build-dir` per
  worker) or compact context between milestone commits.

## Optional compiler references (`../../MSVC6-decomp`, `../../MSVC6-tooling`)

- **Start with [MSVC6-QUICKREF.md](MSVC6-QUICKREF.md), then grep [MSVC6-BEHAVIOR.md](MSVC6-BEHAVIOR.md):** Living reference of verified VC6 (`msvc6.0`/`6.4`/`6.5`) behaviors discovered during `shine-rust/decomp/` (pass pipeline, CFG/RPO, `cross_jump_into_fallthrough`, `block_mover`, stack packing, narrowing stores, intrinsics, EH flags, `.data`/`.bss` COMDATs, and open investigations). Check it before re-reading `../../MSVC6-decomp` or `../../MSVC6-tooling`, and update `MSVC6-BEHAVIOR.md` in the same commit whenever a new VC6 behavior is confirmed by a real `wibo`/VC6 compile.

Sibling repos next to `shine-rust/` (from the SMSG-decomp project). Neither is needed for the build/diff/verify loop; consult them only after `scripts/auto_search.py` has failed on a stubborn function (2-round cap).

- **MSVC6-decomp** (read-only, does **not** build): Ghidra output of CL/C1/C1XX/C2. **High diagnostic value for stubborn C2 `/O2` mismatches** once automated sweeps plateau. Entry points:
  - `c2/frame/` (`pack_stack_slots.c`, `order_stack_object.c`, `join_or_create_stack_slot.c`, `count_stack_object_references.c`, `sort_stack_slots_by_density.c`, `stack_frame_layout_pass.c`): under `/O2`, VC6 orders stack objects by `(size asc, refs desc, first-seen)`, greedily packs non-interfering locals by scanning slots **backwards**, and for frames `> 0x80` B runs an unstable mid-pivot quicksort by `(refs * 1000) / size` — **before** `jump_optimize`/`cross_jump`/`block_mover` (`compile_functions.c:275-309`).
  - `c2/flowgraph/` (`cfg_build_edges.c`, `cfg_edge_new.c`, `cfg_dfs_rpo.c`, `cfg_relayout_rpo.c`, `compact_loop_body.c`, `optimize_loops_and_layout.c`): `cfg_edge_new` prepends edges to `block->succs`, so branch edges are visited before fallthrough in `cfg_dfs_rpo` and RPO (`cfg_relayout_rpo`) keeps `if`/`else` in source order. Because DFS cannot interleave sibling subtrees, a single `if`/`else if` chain can never place part of branch A between later branches B and C; when a binary shows that layout, look for a **second sequential `if`/phase** whose redundant condition `globopt` / `thread_cond_branch_by_implication` later threads away (this solved `CServer::GameRulesUpdateMatchStateAndLimits`, 3,222 -> 0 diffs). `compact_loop_body` runs in both `optimize_flow_graph_initial` and `cfg_reanalyze`, keeping loops contiguous until `block_mover`.
  - `c2/postopt/block_mover.c` + `jump_optimize.c` + `sink_common_tail_pair.c`: `block_mover` Pass 1 is the only late pass that can split a contiguous block or loop — for an unconditional `jmp L` (`pcVar3`) followed by label `first`, where `L` appears later and `L->prev` (`last`) is an unconditional `jmp`/`ret`, it moves `[first..last]` right after the **first** unconditional `jmp`/`ret` after `L` (`pcVar7`), deletes `pcVar3`, and resumes scanning at `local_10 = first` (skipping the moved-over prefix). `sink_common_tail_pair` runs right before `block_mover` and can turn a join label `L`'s predecessor into a fall-through (blocking Pass 1 on jumps to `L`, while enabling Pass 1 on jumps to the shared tail instead). Pass 2 splices a single basic block `L` if it has no fall-through pred and no internal labels, else clones `<= 20 B` under `/O2`. Note that VC6 emits `.data` string literals in **post-`block_mover` final code order**, not lexical C++ source order, so `.data` order fingerprints the final basic-block layout.
  - `c2/sched/` (`sched_compute_priorities.c`, `sched_ready_insert.c`, `sched_select_cycle.c`, `sched_pick_unit_p5.c`, `sched_build_dependency_graph.c`): `/G5` priority formula (`height`, `nsucc`, `branch_feeder`, U/V pairing boost), tie-breaking by pre-scheduling tuple `index`, and `stack_slot_aliased_symbols` memory-dependency edges.
  - `c2/regalloc/` (`global_color_registers.c`, `score_live_ranges.c`, `build_live_ranges.c`, `insert_live_range_by_priority.c`, `choose_register_for_live_range.c`, `make_constant_candidate_operand.c`): live ranges sort by `(priority desc, tie desc)` where `web->tie = tuple_ordinal`, `priority` weights by `1 << loop_depth`, and `choose_register_for_live_range` scores neighbour preferences and `+weight * 100` for single-reg neighbours.
  - `c2/x87/` (`x87_fold_fxch_into_load_order.c`, `x87_block_fxch_scheduling.c`, `x87_arith_peephole.c`).
  - `c2/inline/` (`/Ob1` vs `/Ob2`), `c1xx/classes/` (vtable/class layout), `c2/eh/`.
  It is a hypothesis source: confirm every idea with a real `wibo` compile; do not treat it as proof.
- **MSVC6-tooling** (Rust workspace, `cargo build --locked -p msvc6t`; `cargo` is installed, toolchain pinned to 1.98.0): **situational, lower value for `/O2` `ShineEng` codegen**.
  - Most useful: `probes/*.expect` (~170 small C/C++ programs documenting verified VC6 rules: `/Ob1` vs `/Ob2`, switch table selection, callee-saved push order, stack probes, inline/template emission order, e-number/EH rules, linker ICF/IAT ordering); `CL /Bk` IL decoding (`msvc6-il`, `msvc6t il dump|funcs|ids`); and `crates/msvc6-il/src/inline.rs` inliner budget model (`FREE_CB=40`, `RUNNING_CAP=35000`, `root_budget = clamp(2*cb, 1000, 35000)`).
  - Caveats (avoid wasted effort on `/O2` `ShineEng` WIPs): `frameorder.rs` and `c2-od-frame-*` model `/Od` name-hash frames, **not** `/O2` `pack_stack_slots`; `labelsweep`/`c1price`/`hdrcombo` target `fe->id % 64` constant-candidate hashing (`make_constant_candidate_operand.c`), which empirically tested flat on 10/11 `ShineEng` WIPs (and showed no improvement on the 11th); `bssplan`/`dataseat`/`link-*` are mainly relevant to `.bss`/LINK/IAT ordering (e.g., `link_rendogl.py`), not `ShineEng`'s remaining WIP functions.
  Its runners need a configured Wine/native VC6 (we already have `tools/msvc6.4` via `wibo`), so use the probes and `.expect` files as documentation first and the CLI second.
- **Usefulness verdict:** `MSVC6-decomp` has high diagnostic value for stubborn `/O2` C2 stack-packing, `block_mover`, scheduling, regalloc, and x87 diffs; `MSVC6-tooling` is low-to-moderate and situational (best for `probes/*.expect`, `/Bk` IL/inliner budgets, and `RendOGL` LINK/BSS/IAT ordering). Neither replaces `auto_search.py` for ordinary expression/operand sweeps. Search `probes/*.expect` by keyword first (cheap), read `MSVC6-decomp` only for the specific pass, and note any rule you rely on in the function's commit message.
