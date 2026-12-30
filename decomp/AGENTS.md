# Matching C++ decompilation

These instructions apply inside `decomp/`. Follow [the repository guide](../AGENTS.md)
for binary verification, Ghidra, validation and commits. The Rust port's latitude
to change implementation details stops here. Reconstruct VC6-compatible C++
that reproduces the original x86 instructions, including observable quirks and
bugs. Keep fixes and modernization in the separate port.

## Establish a baseline

- Read [README.md](README.md) for setup. Use the relevant `config/*_symbols.json`
  for the binary, SHA-256, translation unit, compiler, flags and function ranges.
  Verify the binary before analysis. Check the current source and working tree
  for concurrent edits. Treat published progress as a snapshot.
- Run these commands from `decomp/` before changing C++ and again before
  integration. Save the first report outside the tree for per-function comparison.

  ```sh
  python3 scripts/build.py --no-warm
  python3 scripts/diff_func.py
  ```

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
3. During iteration, rebuild the affected unit and inspect the target report.
   For example, with the other objects already built:

   ```sh
   python3 scripts/build.py --unit math_util --no-warm
   python3 scripts/diff_func.py --target RendOGL --only-diffs --verbose
   ```

4. Locate the first meaningful instruction difference. A changed instruction
   length can shift every later byte. Test one source hypothesis at a time;
   track attempted variants and their effects in temporary notes. If stalled,
   revisit the ABI, data layout and compiler evidence before further edits.
5. Never force a match with embedded bytes, artificial padding, hand-written
   assembly substitutes, broader masks or shortened ranges. Require independent
   evidence for changes to boundaries, flags or matcher logic.

## Coordinate parallel work

For multi-unit requests, delegate independent units when subagents are available.
Keep small tasks local. Give each worker its DLL, VAs, source path, baseline
and allowed files. One worker owns each translation unit. Use independent
read-only review for stubborn mismatches; supply both instruction listings
and ask for the first divergence and a testable explanation.

The coordinator owns shared headers, configuration, live Ghidra edits,
`progress.json` and commits. Workers propose shared changes to the coordinator.
Isolate build outputs and Wine prefixes for concurrent builds; otherwise
serialize builds and comparisons. Workers report changed files, match deltas,
failed hypotheses and unresolved issues.

## Accept and record results

- Rebuild all units after integration. Compare individual functions with the
  baseline, including other users of changed headers. Preserve existing matches;
  investigate any regressions even when aggregate coverage improves.
- Distinguish raw byte equality from relocation-masked matches. Check masked
  operands against the intended symbols and addends. A masked match alone
  cannot establish the linked addresses or uniquely recover the original source.
- After a verified milestone, run `python3 scripts/diff_func.py --write-progress`
  across all targets. Review the generated diff for unrelated changes. Never
  hand-edit match counts. Commit only the reviewed milestone files.
