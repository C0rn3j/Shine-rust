# MSVC 6.0 Quick Reference

Compact starting sheet for matching VC6 (`msvc6.0` / `6.4` / `6.5`) decompilation.
For deep pass mechanics, SP4 trace addresses, and verified case studies, grep or
slice [MSVC6-BEHAVIOR.md](MSVC6-BEHAVIOR.md) instead of reading it in full:

```sh
grep -n "^## " decomp/MSVC6-BEHAVIOR.md
grep -n -i "<keyword>" decomp/MSVC6-BEHAVIOR.md
```

---

## Toolchains & Flags

| Toolchain | `CL.EXE` | `C2.DLL` | `LINK.EXE` | Primary Targets |
|---|---|---|---|---|
| `msvc6.0` | `12.00.8168` | `12.00.8168` | `6.00.8168` | `ShineMap_v50.exe` |
| `msvc6.4` | `12.00.8804` | `12.00.8799` | `6.00.8447` | `RendOGL.dll`, `ShineEng.dll`, `RendD3D8.dll`, `ShineMap_v51.exe` |
| `msvc6.5` | `12.00.8804` | `12.00.8966` | `6.00.8447` | 7 SP5 C++ objs in `RendOGL.dll` |

- `/O2` expands to `/Og /Oi /Ot /Oy /Ob1 /Gs /GF /Gy`.
- Typical unit flags: `/nologo /c /O2 /G5` (+ `/GX` for C++ EH, `/Ob2` for aggressive inlining).
- `/GX` vs `/GX /EHc-` vs `/EHsc-` significantly changes EH state numbering, `fcomp` folding of `extern "C"` float returns, and spill slots.
- `wibo 1.3.0` can fail in eight-file `/Yu` batches and crash at 21 or more (`decompals/wibo#186`). `try_match.py` caps batches at eight and retries missing objects individually.

---

## C2 Pass Pipeline Order (`compile_functions.c:260-330`)

1. `global_color_registers`
2. `local_color_registers`
3. `split_memory_operands_g5` (`/O2 /G5`)
4. `stack_frame_layout_pass` → `compute_frame_size` (before jumpopt/block_mover!)
5. `vb_merge_entry_zero_stores`
6. `generate_prolog_epilog`
7. `jump_optimize` (`g_jumpopt_no_crossjump = 1`)
8. `final_lowering_peepholes`
9. `g_jumpopt_no_crossjump = 0`
10. `seh_lower_local_unwinds`
11. `jump_optimize` (cross-jumping + tail sinking enabled, up to 17 sweeps)
12. `block_mover`
13. `coalesce_label_runs` → `remove_dead_labels` → `remove_unreachable_after_terminators`
14. `late_register_value_cse`
15. `schedule_instructions` → `post_schedule_merge_moves` → `late_stack_temp_forwarding`

---

## High-Frequency Codegen Rules

### CFG, Cross-Jumping & `block_mover`
- **DFS / RPO order:** `cfg_edge_new` prepends edges, so branch edges precede fallthrough. A single `if`/`else if` chain cannot interleave branch A between B and C — look for a second sequential `if`.
- **`cross_jump_pair` (`/O2`):** stops counting at total `>= 20 B`, requires `> 20 B` for a fresh pair (exact `20` rejects!). Surviving anchors accumulate credit (`counted + max(c1, c2)`).
- **`cross_jump_into_fallthrough`:** no 20-byte limit; retargets identical `mov eax, 1; jmp L_epilog` to a fallthrough block, stopping at conditional branches under `/O2`.
- **`block_mover`:** Pass 1 moves `[first..last]` past the first unconditional `jmp`/`ret` after `L` (only late pass that splits a loop). Pass 2 clones blocks `<= 20 B` under `/O2` (EH epilogue = 19 B).
- **Preceding TU functions matter:** SP4 leaves `esp_params`/`esp_locals` flags set from a preceding FPO function during `tuple_encoded_length` in late jumpopt.
- **Duplicate source exits vs `goto fail`:** identical exit statements merge late (after regalloc), while a shared label changes pre-regalloc live ranges and spills.

### Stack Frame Packing & Variable Lowering
- **Ordering under `/O2`:** `(size asc, refs desc, order reaching final count)`. Backwards greedy scan; frames `> 0x80 B` run unstable mid-pivot quicksort by `(refs * 1000) / size`.
- **Pre-`cross_jump` ref counts:** `count_stack_object_references` runs before `cross_jump` and `late_stack_temp_forwarding`. Duplicating stores on converging paths bumps ref counts even if later merged.
- **Block-scoped vs function-scoped arrays:** block-scoped buffers reuse slots; function-scoped buffers reserve distinct slots.
- **Narrowing stores:** direct `(uchar)ptr->field` emits `mov cl, [reg+off]`; staging via `int` emits 32-bit load + low-byte store.
- **Named local vs `$T` temp:** staging an expression in a user local (`cls == 4`) changes slot selection vs anonymous parameter temp (`cls == 3`).
- **Frames `>= 4096 B`:** emit `__chkstk` call.

### Register Allocation, `/G5` Scheduling & x87
- **Local scratch rotation:** `g_local_rotation_cursor` (`eax, ecx, edx`) resets once per function, not per block. Adding/removing one temp shifts later scratch reg picks.
- **Global coloring:** sorts by `(priority desc, tuple_ordinal desc)`; loop depth weights by `1 << loop_depth`.
- **Macro vs inline function:** vector `Dot` macro vs `inline float Dot(...)` can swap `fld`/`fmul` operand order with identical byte length.
- **x87 product grouping & reuse:** `A + (B + C)` vs flat sum changes `faddp` boundaries and rounding. Reusing `max = 255.0f / max; rgb[i] *= max;` drops a jump and switches `fld st(0); fmul [rgb]` to `fld [rgb]; fmul st, st(1)`.
- **Explicit `(float)` casts / `double` locals:** `double inv = 1.0f / len;` still divides as `float` and can flip `fld`/`fmul` order.
- **`volatile` barriers:** `flags & 0x40` calls `sched_make_barrier` in `/G5` scheduler and skips `late_register_value_cse` (avoid unless proven required).
- **SIB base/index order:** counter lifetime (reused vs fresh `int`) or pointer declaration order flips `[base+index]` vs `[index+base]`.
- **Sched window cap:** non-emitting x87 `0x162` markers count toward SP4's 81-tuple `sched_region_end` window.
- **Loop header updates & declaration order:** moving `src++` / `count = 0` / pointer init across adjacent statements shifts local rotation and register selection across the whole function.

### Inlining, Intrinsics, EH & Linker
- **Inliner budget:** `FREE_CB = 40`, `RUNNING_CAP = 35000`, `root_budget = clamp(2 * cb, 1000, 35000)`. `#pragma inline_depth(N)` overrides per callsite.
- **Intrinsics:** `strcpy`, `strcat`, `memset` inline as `repnz scasb`/`rep movsd`/`rep stosd`; `_strlwr`, `strstr`, `_stricmp`, `_strnicmp`, `sprintf` stay MSVCRT imports.
- **Header hygiene:** even unused declarations/enums/prototypes in headers can shift C2 symbol IDs and instruction order — keep includes minimal.
- **`.data` string order:** emitted in post-`block_mover` final code order (fingerprints final CFG layout). Empty `""` is a `.bss` COMDAT.
- **`throw()` on imports:** under `/EHsc-`, marking `_stricmp` / `strtok` `throw()` can switch `cmp eax, ebx` to `test eax, eax` and reorder spills.
- **`.text$x` padding:** 16-byte aligned with `0xCC` (`INT3`).

---

## Workflow & CLI Cheat Sheet

- **`inspect_ghidra.py --pair`:** normalizes `DAT_*` / `FUN_*` / `LAB_*` / `s_*_<VA>` suffixes by default (`--exact-pair` disables). Use `--strings` to resolve referenced PE strings inline or `--strings-range 0xSTART..0xEND` to dump a `.rdata` range.
- **Inline `// @va` annotations:** place `// @va [sym=<sym>] [name=<csv_name>] v50=0x... [v51=0x...]` above a function; both `score_unit.py` and `register_sym.py --all-matched` honor them (including 1-level `#include "..."` wrappers).
- **`auto_search.py --template` syntax:** use `/*@name: opt1 | opt2 @*/` inline or `/*@AXES {"name": ["opt1", "opt2"]} @*/` with `/*@name@*/` placeholders (no `/*@if ... @*/`).
- **Compact progress check:** `git diff -U0 decomp/progress.json | grep -E '^[+-]\s*"(name|source)":'` (plus the 1-line delta printed by `diff_func.py --write-progress`).
- **Check sibling targets first:** grep `src/ShineEng/` and `src/RendOGL/` for shared engine classes (e.g. `CResFile`) before reading Ghidra output from scratch.
