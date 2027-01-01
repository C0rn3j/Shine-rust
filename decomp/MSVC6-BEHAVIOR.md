# MSVC 6.0 Compiler Behavior Reference

Concise, living reference for verified Microsoft Visual C++ 6.0 (`msvc6.0` / `msvc6.4` / `msvc6.5`) code generation, optimization, layout, and linking behaviors discovered during matching decompilation in `shine-rust/decomp/`.

> **Maintenance rule:** Check this document **before** re-reading `../../MSVC6-decomp` or `../../MSVC6-tooling`. Whenever a new VC6 rule is confirmed by a real `wibo`/VC6 compile, add or update a bullet in the matching section citing the `MSVC6-decomp` source file (when applicable), the verified behavior, and the `shine-rust/decomp/` example (unit + VA). Keep current verified facts only — no session logs.

---

## Toolchains & Flag Presets

From PE Rich headers (`RendOGL.dll`, `ShineEng.dll`, `RendD3D8.dll`, `ShineMap.exe`):

| Toolchain | `CL.EXE` | `C2.DLL` | `LINK.EXE` | Primary usage |
|---|---|---|---|---|
| `msvc6.0` | `12.00.8168` | `12.00.8168` | `6.00.8168` | `ShineMap_v50.exe` (55 C++ objs, 143 C objs) |
| `msvc6.4` | `12.00.8804` | `12.00.8799` | `6.00.8447` | Primary for `RendOGL.dll` (85 C++ objs), `ShineEng.dll` (285), `RendD3D8.dll` (71), `ShineMap_v51.exe` (66) |
| `msvc6.5` | `12.00.8804` | `12.00.8966` | `6.00.8447` | 7 SP5 C++ objs in `RendOGL.dll` |

Common flag presets:
- **`/O2` expansion:** `/Og /Oi /Ot /Oy /Ob1 /Gs /GF /Gy`.
- **Standard unit flags:** `/nologo /c /O2 /G5` (add `/GX` for C++ EH, `/Ob2` when more aggressive inlining is used).
- **CRT startup / array helpers:** `/O1 /G5 /Gy` (`renderer_crt_start.cpp`, `renderer_crt_arrays.cpp`).
- **RTTI:** `/GR` (`renderer_rtti.cpp`).
- **EH variants:** `/GX` vs `/GX /EHc-` vs `/EHsc-` — meaningfully alters EH state numbering and register/stack spills (see [Exception Handling & CRT Initializers](#exception-handling--crt-initializers)).

---

## C2 Pass Pipeline Order

From `../../MSVC6-decomp/c2/driver/compile_functions.c:260-330`:

1. `global_color_registers`
2. `local_color_registers`
3. `split_memory_operands_g5` (when global opt + favor speed)
4. `stack_frame_layout_pass` → `compute_frame_size`
5. `vb_merge_entry_zero_stores`
6. `generate_prolog_epilog`
7. `jump_optimize` (with `g_jumpopt_no_crossjump = 1`)
8. `final_lowering_peepholes`
9. `g_jumpopt_no_crossjump = 0`
10. `seh_lower_local_unwinds` (when SEH attrs present)
11. `jump_optimize` (cross-jumping + tail sinking enabled)
12. `block_mover`
13. `coalesce_label_runs` → `remove_dead_labels` → `remove_unreachable_after_terminators`
14. `late_register_value_cse`
15. `schedule_instructions` → `post_schedule_merge_moves` → `late_stack_temp_forwarding`

Stack layout happens **before** `jump_optimize`, `cross_jump`, and `block_mover`.

---

## CFG Layout, Cross-Jumping, Tail Sinking & Epilogue Cloning

- **Shared tails after register allocation** (VC6 SP4 `/O2 /G5 /GX`): A single exit sequence in the assembly can come from identical statements at separate source exits. C2 allocates registers before late tail merging, so replacing those statements with a jump to one shared source block can change scratch registers and spill code. A redundant loop-exhaustion test can also affect block layout even when optimized away. Test the exit structure and the exhaustion test together.

- **DFS / RPO ordering** (`c2/flowgraph/cfg_build_edges.c`, `cfg_edge_new.c`, `cfg_dfs_rpo.c`, `cfg_relayout_rpo.c`):
  - `cfg_edge_new` **prepends** outgoing edges to `block->succs`, so **branch edges are visited before fallthrough** in `cfg_dfs_rpo`.
  - Because DFS cannot interleave sibling subtrees, a single `if`/`else if` chain can never place part of branch A between later branches B and C. When a binary shows that layout, look for a **second sequential `if`/phase** whose redundant condition `globopt` / `thread_cond_branch_by_implication` threads away.
  - Verified example: `CServer::GameRulesUpdateMatchStateAndLimits` (3,222 → 0 diffs).
- **Loop compaction** (`c2/flowgraph/compact_loop_body.c`): runs in both `optimize_flow_graph_initial` and `cfg_reanalyze`, keeping loops contiguous until `block_mover`.
- **Single epilogue emission** (`c2/frame/generate_prolog_epilog.c`, `c2/eh/cxx_eh_emit_epilog.c`): C2 initially emits a single `L_epilog` at `fn->cfg->last->end`, and every `return` initially jumps to `L_epilog`.
- **`cross_jump_pair`** (`c2/postopt/cross_jump_pair.c:61-95`): under `/O2`, when neither tail follows an unconditional jump or return, C2 sums encoded instruction lengths from the start of the common suffix. **Counting stops at the first total ≥ 20 bytes, but a fresh pair needs > 20 bytes** unless there is an internal jump to split at. Landing exactly on 20 can therefore reject a much longer suffix. A prior merge can also contribute a saved size credit. In a VC6 SP4 trace, `fnstsw; test; jne; fld; fcomp` counted as `2 + 3 + 6 + 3 + 6 = 20`; C2 skipped the remaining instructions and rejected the pair. Use the branch encoding at this pass, before final jump shortening.
- **`cross_jump_into_fallthrough`** (`c2/postopt/cross_jump_into_fallthrough.c`): has **no 20-byte size limit**. If a return-value block (e.g. `mov eax, 1`, 5 B) falls directly through into `L_epilog`, every other matching `mov eax, 1; jmp L_epilog` in the function is retargeted to that fallthrough block. Once merged, `block_mover` cannot clone the combined 24 B block. Under `/O2` (`g_opt_favor_speed != 0`), `cross_jump_into_fallthrough.c:27` stops at any conditional branch (`a->kind == 0x11 && (a->cond_cells != NULL || a->op == 0x18b)`), whereas `cross_jump_pair` can cross conditional branches when merging two unconditional jumps.
- **`sink_common_tails_of_label` / `sink_common_tail_pair`** (`c2/postopt/`): only runs when the target label has **no fall-through predecessor** (`tuple_prev_real(label)` is unconditional `jmp`/`ret`), with no 20-byte cap. It can turn a join label's predecessor into a fall-through (blocking `block_mover` Pass 1 on jumps to `L`, while enabling Pass 1 on jumps to the shared tail).
- **`pass_merge_return_tails`** (`c2/lower/pass_merge_return_tails.c:24`): gated on `g_opt_favor_speed == 0` (`/O1`/`/Os` only; inactive under `/O2`).
- **`block_mover`** (`c2/postopt/block_mover.c`):
  - **Pass 1** is the only late pass that can split a contiguous block or loop: for an unconditional `jmp L` (`pcVar3`) followed by label `first`, where `L` appears later and `L->prev` (`last`) is an unconditional `jmp`/`ret`, it moves `[first..last]` right after the **first** unconditional `jmp`/`ret` after `L`, deletes `pcVar3`, and resumes scanning at `local_10 = first` (skipping the moved-over prefix).
  - **Pass 2** splices a single basic block `L` if it has no fall-through predecessor and no internal labels; otherwise it clones blocks **`<= 20 B`** under `/O2` (`<= 2 B` under `/O1`).
  - A C++ EH epilogue restoring `fs:[0]`, popping 3 callee-saved registers (`edi`, `esi`, `ebx`), restoring `esp`/`ebp`, and executing `ret 4` is **19 B (`<= 20 B`)** — so unmerged `return` sites each receive a cloned epilogue under `/O2`.

---

## Stack Frame Packing & Variable Lowering

- **`pack_stack_slots` / `sort_stack_slots_by_density` / `order_stack_object`** (`c2/frame/`):
  - Under `/O2`, VC6 orders stack objects by `(size asc, refs desc, first-seen)`, greedily packs non-interfering locals by scanning slots **backwards**, and for frames `> 0x80` B runs an **unstable mid-pivot quicksort** by `(refs * 1000) / size`.
  - **FPO parameter-slot reuse retry** (`c2/frame/pack_stack_slots.c`): when `fpo_or_aligned != 0`, at least one local packed into a parameter slot (`local_c > 0`), and total local bytes exceed `0x6f`, `pack_stack_slots` discards all slots and repacks locals without reusing parameter slots.
  - **Pre-`cross_jump` ref counts & `late_stack_temp_forwarding`** (`c2/frame/count_stack_object_references.c`, `c2/sched/late_stack_temp_forwarding.c`, `c2/driver/compile_functions.c:275-320`): `count_stack_object_references` counts unweighted `+1` per src/dst operand *before* `jump_optimize`/`cross_jump` and `late_stack_temp_forwarding`. Stores duplicated across converging paths (which `cross_jump` later merges back to 1 store with 0 extra bytes) increase `order_stack_object` / `sort_stack_slots_by_density` ref counts; similarly, single-def/single-use `cls == 3` temps forwarded by `late_stack_temp_forwarding` still contributed refs during frame packing.
    - Verified example: `CIdealWorld::StepBotNavigationPath` (`0x100d2a20`, 44 → 0 diffs) — initializing `down = -64; up = 18;` on the 3 non-`break` paths of `if (path.cursor > 0)` lifts `_up` from 6 → 8 pre-`cross_jump` refs so it packs ahead of `_obstacle` (7) and sorts at `[ebp-0x70]` between `_radius` (8) and `_step` (8).
  - **User local (`cls == 4`) vs anonymous `$T` parameter temp (`cls == 3`) packing + `CopyPosition`/`ScaleVelocity` x87 order**: staging an expression into a local (`float sq = ...; InverseLength(sq);`) changes its `pack_stack_slots` slot selection relative to anonymous `$T` temps, and splitting a fused vector scale into `CopyPosition` + `ScaleVelocity` matches `fld st(0); fmul` vs `fld mem; fmul st,st(1)`.
    - Verified example: `AICallback_OTHER_Deviation_Think` (`0x100ac8a0`, 116 → 0 diffs) — staging `float sq` in `NormalizeProjectileDirection` eliminates all 108 stack-slot diffs, using `CopyPosition` + `ScaleVelocity` in cases 7–10 eliminates the final 8 x87 diffs, and placing it after `EvaluateBotDeviationStepCost` (`0x100ac560`) naturally supplies the FPO context without `FpoContext0`.
  - Caveat: `MSVC6-tooling`'s `frameorder.rs` and `c2-od-frame-*` model `/Od` name-hash frames, **not** `/O2` `pack_stack_slots`.
- **Block-scoped vs function-scoped arrays**: non-overlapping block-scoped buffers share stack slots; declaring them at function scope reserves distinct slots.
  - Verified example: `mfOpen` (`0x2007b0d0`) matches `sub esp, 0x1f0` only when `sub[64]`, `FindDataA fd` (`0x118`), and `stem[128]` are function-scoped.
- **Narrowing struct-field stores**: assigning `pfd.color = (uchar)cvar->integer_value;` directly emits an 8-bit load (`mov cl, byte ptr [reg+0x10]`), whereas staging through a local `int c = cvar->integer_value; pfd.color = c;` emits a 32-bit load followed by a low-byte store (`mov eax, [reg+0x10]; mov [ebp-0x2f], al`).
  - Verified example: `OGLRenderer::InitializeWindowsOpenGLContext` (`0x2005aea0`, `src/RendOGL/gl_driver.cpp`).
- **Stack probes (`__chkstk`)**: frames `>= 4096 B` emit a call to `__chkstk` (`0x2008b680` in `RendOGL.dll`, 47 B from VC98 SP6 `msvcrt.lib`).

---

## Register Allocation, `/G5` Scheduling & x87

- **x87 return values from `extern "C"` calls** (VC6 SP4 `/O2 /G5`): With `/GX`, a `float` result assigned to a local and immediately compared against a memory operand can compile directly to `fcomp`. Appending `/EHc-` removes the assumption that C-linkage calls cannot throw and can retain an `fst` to the local before the same `fcomp`. The comparison still uses `st(0)`. Check exception flags before changing the local's qualifiers.

- **Scale-one indexed loads** (`/O2 /G5`): Reusing an earlier loop counter versus declaring a fresh `int` in the loop initializer can exchange the base and index fields of the x86 SIB byte while preserving both register assignments. For `[base + index + displacement]` mismatches, test the counter lifetime as well as operand order.

- **Global coloring, pressure splitting & reload hoisting** (`c2/regalloc/global_color_registers.c`, `score_live_ranges.c`, `build_live_ranges.c`, `insert_live_range_by_priority.c`, `choose_register_for_live_range.c`, `mark_register_pressure_splits.c`, `split_uncolourable_live_range.c`, `place_split_points_for_range.c`, `split_live_range_regions.c`, `hoist_candidate_reloads.c`, `insert_upward_exposed_reloads.c`):
  - Live ranges sort by `(priority desc, tie desc)` where `tie = tuple_ordinal`.
  - Priority weights by `1 << loop_depth`; neighbour preference adds `+weight * 100` for single-register neighbours.
  - Constant-candidate hashing (`fe->id % 64` in `make_constant_candidate_operand.c`) empirically tested flat on 10/11 `ShineEng` WIPs (no gain on the 11th).
  - When a live range cannot be colored across a high-pressure region, `place_split_points_for_range` inserts split markers and `hoist_candidate_reloads` hoists upward-exposed reloads to the nearest common dominator whenever the reload path is clear.
  - Verified example: `AICallback_RL_Deviation_Think` (`0x100ab380`, **now 0 diffs, zero `volatile`s**, integrated in `src/ShineEng/ideal_evasion.cpp`) — removing both `volatile` casts, matching sibling `AICallback_GL_Deviation_Think`'s `goto apply;` on `action = 3`, and writing explicit `if (blast > 200 && closest > 64) { action = 0; goto apply; }` stops the live-range split/hoist at `+0x37b` (`mov ebx, [esp+0x6c]`) and matches all 3,068 B byte-for-byte.
- **Local scratch register rotation under `/O2`** (`c2/regalloc/local_color_registers.c:32`, `select_local_register.c:25-60`, `assign_source_operand_registers.c`, `assign_destination_operand_registers.c`):
  - `g_local_rotation_cursor` resets to `g_local_register_order` (`eax, ecx, edx, ...`) **once per function** (not per basic block). Under `/O2` (`g_opt_favor_speed != 0`), local temps without a copy/`LEA`-base preference rotate round-robin across `{eax, ecx, edx}` (`id <= 3`) continuously in linear `fn->cfg` tuple order; only rotation-loop picks advance it (not `order_next` coalescing, global regalloc, or post-regalloc `split_memory_operands_g5` splits).
  - `select_local_register.c:36` only sets `order_next = base` for `LEA` when `scale == 1` and `disp == 0`; scaled `LEA`s (`[eax+eax*4]`) have no base preference and advance `g_local_rotation_cursor`.
  - Verified example: `CIdealWorld::FindBotPathToTargetList` (`0x100dbe50`) — adding/removing one temp before `+0x11a..+0x136` (where `edx` is held by `next`) shifts the `{eax, ecx}` cursor by 1, flipping `xor ecx, ecx; mov cl, [ebx+0xfd]` ↔ `xor eax, eax; mov al, [ebx+0xfd]`.
- **`/G5` instruction scheduler** (`c2/sched/sched_compute_priorities.c`, `sched_ready_insert.c`, `sched_select_cycle.c`, `sched_pick_unit_p5.c`, `sched_build_dependency_graph.c`, `sched_release_prologue_epilogue.c`, `sched_break_dep_by_displacement.c`, `sched_dynamic_priority.c`, `sched_flags_def_unused.c`, `sched_add_dest_deps.c`, `sched_new_node.c`, `stack_slot_aliased_symbols.c`):
  - **Priority, `eflags`, & aliased stack slots:** static priority sums shifted `branch_feeder`, `height`, `nsucc`, `critical_path`, `reads_memory` (`sflags & 1`), and FP `writes_memory`; `sched_dynamic_priority` adds U/V pairing boost (`sched_can_pair_uv`) for ready or latency-0 single-pred successors; ties break by pre-scheduling `node->index`. `sched_flags_def_unused` omits WAW `eflags` edges when unused; stack locals sharing a slot with an address-taken symbol (`flags5 & 2`) route through `g_sched_store_list`/`g_sched_load_list`.
  - **`volatile` barriers** (`c2/sched/sched_build_dependency_graph.c:70,102,132`): any operand with `flags & 0x40` (`volatile`) calls `sched_make_barrier(node)`, creating a hard scheduling barrier that prevents `/G5` `schedule_instructions` from hoisting `mov reg, [esp+...]` ahead of callee-saved `push`es. Verified on `AICallback_RL_Deviation_Think` (`0x100ab380`, removing `volatile&` on `obj` + explicit `action = 0; goto apply;` + `action = 3; goto apply;` achieves **0 diffs / 3,068 B**) and `ServerExtractMapNameAndIntermissionSpawn` (`0x10055b10`, `char* volatile text` pins `mov [esp+0x1c], edx` at `+0x47` and blocks `lea ecx, [esp+0xb0]`).
  - **FPO prologue/epilogue scheduling release** (`c2/sched/sched_release_prologue_epilogue.c`, `sched_break_dep_by_displacement.c`, `sched_select_cycle.c:44-63`): for FPO functions (`fn->flags & 0x10`), C2 releases up to 10 callee-save `push`es into the entry block so `/G5` interleaves them with early body loads and dynamically adjusts `[esp+N]` displacements (`sched_adjust_memory_operand`) across `push`es; a `volatile` load barrier suppresses this.
- **Late register value CSE** (`c2/postopt/late_register_value_cse.c`):
  - Replaces constant/memory/symbol operands (skipping `volatile`, `flags & 0x40`) with the topmost matching register value class (LIFO `local_40`), explaining `esi` vs `ebx` selection for zero stores such as `__$EHRec$ = 0` in `ServerExtractMapNameAndIntermissionSpawn` (`0x10055b10`).
- **Multiply-by-constant `LEA` lowering & LICM aliasing** (`c2/emit/emit_mul_decomposition.c`, `c2/lower/expand_mul_by_constant.c`, `c2/globopt/mark_loop_invariants.c`):
  - `* 300` lowers as `*3 *5 *5 *4` via temp tuples inserted before `anchor`; `mark_loop_invariants` excludes `g_loop_killed_syms` expanded through `alias_class_members`.
- **x87** (`c2/x87/x87_fold_fxch_into_load_order.c`, `x87_block_fxch_scheduling.c`, `x87_arith_peephole.c`):
  - Inline `Min`/`Max` float comparison emits `fld 1.0f; fcomp st(1); fnstsw ax; test ah, 1; je` (verified in `mfOpen` `0x2007b0d0` Unreal 224v `ScaleByteBrighten` table initialization).
  - Double-precision vs float-precision literals and operand evaluation order directly control x87 stack order and spills.

---

## Inlining, Intrinsics & C++ Idioms

- **Inliner budgets** (`c2/inline/`, `MSVC6-tooling/crates/msvc6-il/src/inline.rs`):
  - `FREE_CB = 40`, `RUNNING_CAP = 35000`, `root_budget = clamp(2 * cb, 1000, 35000)`.
  - `#pragma inline_depth(...)` controls per-callsite cutoffs (verified in `AllocTextureProcedureByType` `0x20002b80`).
- **String/memory intrinsics vs CRT imports**:
  - `#pragma intrinsic(strcpy, strcat, memset)` emits inline `repnz scasb` + `rep movsd` / `rep stosd` (used in `gl_driver.cpp`, `window_create.cpp`, `mfOpen`).
  - `_strlwr`, `strstr`, `_stricmp`, `_strnicmp`, `sprintf` stay `__declspec(dllimport)` MSVCRT calls.
- **Array ctor inlining cutoff**: VC6 inlines the first 37 entries of the named color table initializer (`0x20083b30`, `src/RendOGL/color.cpp`) and calls constructors for the rest; changing the label type from `char*` alters the cutoff.
- **Array `delete[]` flag**: `delete[] mesh` emits deleting-destructor flag `3` (`smm_lifetime.cpp`).
- **By-value args with empty destructors**: under `/GX`, empty destructors still emit unwind handlers (`smd_util.cpp`).
- **Reference parameters prevent hoisting**: passing each counter by reference keeps its load after the preceding call (`scene_status.cpp`).
- **Signed/unsigned comparison & struct assignment**: `32`-byte SMD vertex copy emits 7 dwords leaving the 8th untouched (`smd_util.cpp`).
- **`double inv = 1.0f / length;` vs `float inv = 1.0f / length;` in vector normalization**: in VC6 SP4 `/O2 /G5`, declaring `double inv = 1.0f / length;` still emits `fld DWORD PTR 1.0f; fdiv [len]`, but forces `v[i] *= inv;` to emit `fld [v0]; fmul st, st(1); fstp [v0]; ...; fstp st(0)` instead of `fld st(0); fmul [v0]; fstp [v0]; ...; fmul [v2]; fstp [v2]` (verified in `UpdateBotMovementAndAimControls` `ideal_bot_aim_exact_size_wip.cpp` at `side`, RJ `correction`, `outgoing`, and `incoming`, cutting structural diffs by ~60 insns).
- **Struct-pointer helper vs `const float*` parameter for 3-float copies**: passing a `const float*` parameter (e.g. `Copy3(target, e->origin)`) forces `add reg, 0x1c` before indexed reads (`[reg]`, `[reg+4]`, `[reg+8]`), whereas passing the enclosing struct pointer (`CopyEnt(float* out, CEntity* e)`) reads `[reg+0x1c]`, `[reg+0x20]`, `[reg+0x24]` directly with zero `add` (verified in `UpdateBotMovementAndAimControls` `switch (mainObjective->moveTo)`).
- **`cross_jump_into_fallthrough.c` vs `cross_jump_pair.c` in `/O2`**: per `MSVC6-decomp/c2/postopt/`, `cross_jump_into_fallthrough` stops immediately at any conditional branch when `g_opt_favor_speed != 0` (`(cond_cells != 0 || op == 0x18b) && g_opt_favor_speed != 0`), and `cross_jump_pair` swaps `j1`/`j2` (`*swapped = 1`) when `pcVar6` is an unconditional `jmp` (explaining why `c40` failed to merge into `c80` in `FindBotLedgeDropPath`'s `TRY_DROP_D`).

---

## Exception Handling & CRT Initializers

- **Dual catch handlers** (`OGL_CATCH` in `include/ogl_runtime.h`, `src/ShineEng/guard.h`): VC6 emits two catch handlers (throw `char*` by value, then catch-all logging frame name and bare rethrow), a `.text$x` thunk jumping to `___CxxFrameHandler`, and a `FuncInfo` table (`magic = 0x19930520`).
- **`/GX` vs `/GX /EHc-` vs `/EHsc-`**: alters EH state transitions and register/stack spills substantially.
  - Verified examples: `image_formats.cpp` (TIFF raster spill separated from saved `this` under `/EHsc-`), `smd_script.cpp` (`LoadSmdAnimationScript` +422 B with `/EHsc-`), `ai_other_deviation_wip.cpp` and `ai_rl_deviation_wip.cpp` (`/GX /EHc-`) vs `ai_walk_targets_wip.cpp` (`/GX`).
- **`.CRT$XCU` static initializers**: VC6 numbers `_$E` helpers locally; changing declarations can renumber them. Under `/Ob2`, construction and `atexit` registration are combined for early registries (`renderer_cvars.cpp`).

---

## Literals, COMDATs & Linker Layout

- **String literal emission order**: VC6 emits `.data` string literals in **post-`block_mover` final code order**, not lexical C++ source order — so `.data` order fingerprints the final basic-block layout.
- **Empty string COMDAT**: `""` (`??_C@_00A@?$AA@`) is emitted as a zero-initialized `.bss` COMDAT placed in the virtual tail of `.data` with no file bytes (`0x2021469c` in `RendOGL.dll`, verified in `OGLRenderer::LogWindowsPixelFormat` `0x2007a0f0`).
- **Padding / alignment**: pooled strings and static guard names are 4-byte aligned with zeros; `.text$x` handlers are 16-byte aligned with `INT3` (`0xCC`), stopping at the virtual end of `.text`.
- **Duplicate literals**: VC6 can pool or place identical strings at different VAs; `decomp/config/rendogl_literals.json` records per-site `overrides` where needed.
- **`wibo` PCH limit**: `wibo 1.3.0` SIGSEGVs on `/Yu` with `>= 21` files per `CL.EXE` batch (`decompals/wibo#186`); `try_match.py` caps `/Yu` PCH batches at `WIBO_MAX_PCH_BATCH = 16`.

---

## Open Investigations

- **Unmerged `return 1;` epilogues in `RendOGL` `mfOpen` (`0x2007b0d0`, 9 `ret 4`s) and `mfCreateWindow` (`0x2007a720`, 10 `ret 0xc`s):**
  - Sibling `mfOpenDrv` (`0x2007b610`) has only 2 `ret 4`s (6 `mov eax, 1`), and `video_mode.cpp` (`0x2007ae10`) folds `return 1;` normally.
  - Ruled out on `mfOpen`: `/O2`, `/O1`, `/Ox`, `/Og /Oi /Ot`, `/Oy-`, `/Ob0`, `/Ob1`, `/Ob2`, `/Gy`, `/EHsc-`, `/Gr`, `msvc6.0`/`6.4`/`6.5`, `return true`, `int r = ...; if (r) return r;`, `while (1)`, moving `auto_mode` after `for (;;)`, simple `else` nesting, `goto fail;`, and `if (!mfOpenDrv)`.
  - Still open: why `RendOGL.dll` keeps `mov eax, 1` separate from `0x2007b136` when our `wo2.cod` still triggers `cross_jump_into_fallthrough` / merges all `return 1;`s into `$L1596` (check whether `return 0;` actually lands last before `L_epilog` in `alt_goto.cpp` or what stops `cross_jump_pair` / `cross_jump_into_fallthrough`).
- **`ShineEng` 3 remaining tie-breakers (`src/ShineEng/wip/`):**
  - **`CWorldCollision::WorldClipBoxTraceToBrush` (`0x10129c00`, 10 diffs at `+0x49a..+0x4a5`):** single 7-cycle U/V scheduling swap (`xor edx, edx; sub esi, eax` before vs after `mov [esp+0x1c], ecx; mov [esp+0x14], ebx`). Ruled out: all 24 `(x1, y0, y1, sum)` statement orders, `x0`/`column` placements, inline vs local loop bounds, `union`/reference `TraceBoxRadius` aliasing removal, `msvc6.0`/`6.4`/`6.5`, `/G3`/`/G4`/`/G5`/`/GB`/`/Ob2`/`/Ox`/`/GX`, and compiling inside `src/ShineEng/world_trace.cpp`.
  - **`CIdealWorld::FindBotPathToTargetList` (`0x100dbe50`, 13 diffs vol / 19 plain at `+0x11d..+0x136`):** clean `frontier[current][p]` already stays exact-size (`1624/1624 B`) without `volatile`; remaining diff is `lea ecx, [eax+eax*4]; mov eax, edi; xor edi, edi` vs `mov ecx, edi; xor edi, edi; lea eax, [eax+eax*4]` (register/cursor choice on the `*75` LEA vs `p` copy). Ruled out: 1D/2D/struct/`(&frontier[current][0])[p]` indexing, `unsigned`/`short`/`char` `current`/`p`, moving `j = 0` before `node`, and compiling inside `src/ShineEng/ideal_descent_search.cpp`.
  - **`ServerExtractMapNameAndIntermissionSpawn` (`0x10055b10`, 19 diffs at `+0x41..+0x83`):** `char* volatile text` pins `mov [esp+0x1c], edx` at `+0x47` via `sched_make_barrier`. Removing `volatile` (`while (1) { if (!text) break; ... }` with `text` after `found`/`types`/`counts`) matches `+0x3b..+0xa6` structurally 100% (`+9 B` in loop because `text` interferes with callee-saved `edi`/`ebp`/`esi`/`ebx` and reloads `[esp+0x14]` before `Parse`); keeping `volatile` and moving `text` after `found`/`types`/`counts` cuts structural diffs 4 → 2 (`99.6%`) leaving only `edi` vs `ebp` on `counts[0]` and `ebx` vs `esi` on `__$EHRec$ = 0`.
