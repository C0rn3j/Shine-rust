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
   python3 scripts/diff_func.py --target <Target> --only-diffs --verbose
   ```

   Or iterate on one or more standalone candidates with
   [`scripts/try_match.py`](scripts/try_match.py):

   ```sh
   python3 scripts/try_match.py candidate1.cpp candidate2.cpp \
     --target ShineEng --va 0x100c26d0 --end-va 0x100c2e05 \
     --diff --facs out.cod
   ```

   `try_match.py` compiles 1..N candidates in parallel VC6 batches, resolves VAs
   and sizes from `config/<target>_symbols.json` or
   `progress/<target>-function-quality.csv` (with `--end-va` override),
   classifies relocation-masked instruction diffs (`stack-slot` with slot-remap
   summary, `reg-alloc`, `scheduling`, `imm-or-disp`, `codegen`), and emits
   filtered VC6 `/FAcs` source-annotated assembly and stack-frame listings
   (`--facs`, `--facs-func`). It can also be imported directly (`eval_variants`,
   `resolve_target`, `classify_diff`, `emit_facs`).
4. Locate the first meaningful instruction difference. A changed instruction
   length can shift every later byte. Test one source hypothesis at a time;
   track attempted variants and their effects in temporary notes. If stalled,
   revisit the ABI, data layout and compiler evidence before further edits.
5. Never force a match with embedded bytes, artificial padding, hand-written
   assembly substitutes for C++, broader masks or shortened ranges. Require
   independent evidence for changes to boundaries, flags or matcher logic.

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
