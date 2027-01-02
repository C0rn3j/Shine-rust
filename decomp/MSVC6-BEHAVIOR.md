# MSVC 6.0 Compiler Behavior Reference

Concise, living reference for verified Microsoft Visual C++ 6.0 (`msvc6.0` / `msvc6.4` / `msvc6.5`) code generation, optimization, layout, and linking behaviors discovered during matching decompilation in `shine-rust/decomp/`.

> **Maintenance rule:** Check this document **before** re-reading `../../MSVC6-decomp` or `../../MSVC6-tooling`. Whenever a new VC6 rule is confirmed by a real `wibo`/VC6 compile, add or update a bullet in the matching section citing the `MSVC6-decomp` source file (when applicable), the verified behavior, and the `shine-rust/decomp/` example (unit + VA). Keep examples focused on the compiler mechanism. Put match counts, experiments and unresolved cases in the target handoff.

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

**SP4 translation-unit order:** At the late jump sweep, `tuple_encoded_length`
uses the encoder's current ESP adjustment flags for parameters and locals
(`0x107ac384`, `0x107ac388`). C2 sets them for the current function **after**
the sweep (`0x10765d80`, `0x10765f69`). A preceding function that omits its
frame pointer can therefore leave both flags set during size estimation.
In a traced `/O2 /G5 /GX /EHc-` comparison, the same stack moves cost 3 bytes
each in isolation and 4 after that predecessor (ESP addressing adds a SIB).
The 20-byte cross-jump scan stopped after seven versus five moves, changing
which tails merged. Check `esp_params` and `esp_locals` in `vc6_trace.py
--phases` before assuming an isolated function has the original size estimates.

An actual predecessor can also change whether VC6 duplicates an EH
epilogue. With SP4 `/O2 /G5 /GX /Ob2`, `LoadSmaAnimationSections`
(`0x20020790`) alone emits 1,146 bytes. Keeping the same headers and
globals and adding just `LoadSmaBoneAliasGroup` before it produces the
original 1,127 bytes. The success path at `+0x424` jumps to `+0x452`
instead of repeating the register and `fs:[0]` restores and `ret 4`.
The other four changes before the epilogue are branch displacements.

The same ordering effect occurs with constructors. Moving only
`OGLTargaImage::OGLTargaImage` (`0x200888a0`, SP4 `/O2 /G5 /GX`)
from after its four helpers to before them changes 989 bytes to 1,009
and duplicates the EH restore. With the helpers first, the success path
at `+0x353` jumps to the shared epilogue at `+0x36d`.

---

## CFG Layout, Cross-Jumping, Tail Sinking & Epilogue Cloning

- **A switch's error path can change which case owns a shared tail** (SP4 `/O2 /G5 /GX /Ob2`, `patch_edge.cpp`, `0x20034880`). With all six cases returning, reporting a bad edge after the switch makes cases 2 and 1 jump forward to case 5's vector arithmetic and call. Moving the same report and `return -1` into `default:` puts the shared code in case 2 instead. Both versions occupy 928 bytes including the table; the first masked difference is at `+0x116`. Check branch targets even when the size is exact.

- **A shared cleanup label can produce multiple copies of the cleanup** (SP4 `/O2 /G5 /GX`, `window_open_drv_wip.cpp`, `0x2007b610`). Sending four error branches to `fail_unload` reproduced the separate unload calls and jumps to shutdown. Spelling out the unload call in each branch and jumping to shutdown shortened the 2,353-byte draft by 16 bytes, with the first change at `+0x9c`. Try both source forms even when the disassembly repeats the cleanup.

- **Shared tails after register allocation** (VC6 SP4 `/O2 /G5 /GX`): A single exit sequence in the assembly can come from identical statements at separate source exits. C2 allocates registers before late tail merging, so replacing those statements with a jump to one shared source block can change scratch registers and spill code. A redundant loop-exhaustion test can also affect block layout even when optimized away. Test the exit structure and the exhaustion test together.

- **DFS / RPO ordering** (`c2/flowgraph/cfg_build_edges.c`, `cfg_edge_new.c`, `cfg_dfs_rpo.c`, `cfg_relayout_rpo.c`):
  - `cfg_edge_new` **prepends** outgoing edges to `block->succs`, so **branch edges are visited before fallthrough** in `cfg_dfs_rpo`.
  - Because DFS cannot interleave sibling subtrees, a single `if`/`else if` chain can never place part of branch A between later branches B and C. When a binary shows that layout, look for a **second sequential `if`/phase** whose redundant condition `globopt` / `thread_cond_branch_by_implication` threads away.
  - Verified example: `CServer::GameRulesUpdateMatchStateAndLimits`.
- **Loop compaction** (`c2/flowgraph/compact_loop_body.c`): runs in both `optimize_flow_graph_initial` and `cfg_reanalyze`, keeping loops contiguous until `block_mover`.
- **Single epilogue emission** (`c2/frame/generate_prolog_epilog.c`, `c2/eh/cxx_eh_emit_epilog.c`): C2 initially emits a single `L_epilog` at `fn->cfg->last->end`, and every `return` initially jumps to `L_epilog`.
- **`cross_jump_pair`** (`c2/postopt/cross_jump_pair.c:61-95`): under `/O2`, when neither tail follows an unconditional jump or return, C2 sums encoded instruction lengths from the start of the common suffix. **Counting stops at the first total ≥ 20 bytes, but a fresh pair needs > 20 bytes** unless there is an internal jump to split at. Landing exactly on 20 can therefore reject a much longer suffix. A prior merge can also contribute a saved size credit. In a VC6 SP4 trace, `fnstsw; test; jne; fld; fcomp` counted as `2 + 3 + 6 + 3 + 6 = 20`; C2 skipped the remaining instructions and rejected the pair. Use the branch encoding at this pass, before final jump shortening.
- **`cross_jump_into_fallthrough`** (`c2/postopt/cross_jump_into_fallthrough.c`): has **no 20-byte size limit**. If a return-value block (e.g. `mov eax, 1`, 5 B) falls directly through into `L_epilog`, every other matching `mov eax, 1; jmp L_epilog` in the function is retargeted to that fallthrough block. Once merged, `block_mover` cannot clone the combined 24 B block. Under `/O2` (`g_opt_favor_speed != 0`), `cross_jump_into_fallthrough.c:27` stops at any conditional branch (`a->kind == 0x11 && (a->cond_cells != NULL || a->op == 0x18b)`), whereas `cross_jump_pair` can cross conditional branches when merging two unconditional jumps.
- **`sink_common_tails_of_label` / `sink_common_tail_pair`** (`c2/postopt/`): only runs when the target label has **no fall-through predecessor** (`tuple_prev_real(label)` is unconditional `jmp`/`ret`), with no 20-byte cap. It can turn a join label's predecessor into a fall-through (blocking `block_mover` Pass 1 on jumps to `L`, while enabling Pass 1 on jumps to the shared tail).
- **Merge order and jump destinations** (`c2/postopt/cross_jump_label_refs.c`, `cross_jump_pair.c`): C2 walks the destination label's reference list in linked-list order. It takes the first eligible unconditional jump as the anchor and tries later references against it. The anchor normally keeps its tail; a swap can remove it and restart the search. Record this order before the sweep, since it can differ from instruction order.
  - The pass clears the 16-bit credit at jump tuple offset `+0x12` for eligible references on entry. The size test adds the larger of the two credits to the counted bytes. A surviving jump can therefore accept a second merge in the same pass that a fresh pair would reject. In a VC6 SP4 `/O2` trace, an initial 21-byte merge let a 20-byte prefix pass with a score of 41.
  - Check the list again **at entry to `cross_jump_label_refs`** (`0x1072f529` in SP4 at base `0x10700000`, label in `ECX`). Earlier steps in the same sweep can remove a jump and leave its instructions in front of a different jump. Track each jump's current predecessor as well as its reference-list position. In this build `label+0x1c` holds the list head, each node has `next` at `+0` and the referring tuple at `+0xc`, and `tuple+0xc` points to the preceding tuple.
  - **Fallthrough can absorb an earlier jump.** Under `/O2`, `cross_jump_into_fallthrough` can match an unconditional jump immediately before a common cleanup instruction. After fixing labels it removes the matching range up to the current jump. In SP4 the call to `tuple_range_free` at `0x1072faf3` returns to `0x1072faf8`; the store at `0x1072fe16` updates the successor's `prev`. A hardware watchpoint stops at `0x1072fe19`. Inspect the live chain: intervening labels may already have moved.
  - In the size-tested path, distinguish the comparison score from the stored credit. SP4 compares `counted + max(credit1, credit2)` at `0x107306c3`. On success it adds the anchor's old credit again, takes the maximum of that sum and the threshold, and stores the low 16 bits at `0x107306e5`. Thus successive 21-byte matches against one anchor can score 21, 42, then 84.
  - Two surviving copies can perform the same tests with different branch encodings. Compare the decoded destination of each incoming jump even when instruction order, size and stack offsets match. A structural diff that normalizes branch operands can miss the only remaining difference.
  - **Earlier control flow:** `vc6_trace.py --early` records the stream before machine lowering, before global register coloring, on entry to each early jump sweep, before final peepholes and on entry to each late sweep. Each JSONL `early` event has a `stage` and rows `[kind, opcode, type, direct_target_index]`. Indices are local to that snapshot; a missing direct target is `null`, an out-of-stream label is `-1`. The tuple minimum applies independently at each stage. A graph that replays successfully in the late optimizer can still be simplified before it gets there.
  - **Branch origins:** `--allocation` selects functions meeting the tuple minimum before lowering and follows them through the first late sweep entry. It samples before global and local register coloring and at each early sweep. `branches` maps snapshot indices to the first observed stage and index, recognizing in-place lowering of `0x185`/`0x186` to conditional/unconditional jumps. This uses tuple addresses; reuse with the same opcode between snapshots can be invisible. For jumps observed at the return of `tuple_new_jmp_before`, `caller` and optional `split_caller` are return addresses. Edge splits can introduce jumps during live-range construction and global allocation; early jump cleanup can remove them. Use a low enough minimum to retain intermediate snapshots.
  - **SP4 speed optimization:** `jump_optimize` repeats the sweep until it reports no changes, with a maximum of 17 sweeps. A later sweep can merge jumps redirected by an earlier one. The subsequent block mover can move forward ranges and duplicate short blocks. Its speed-mode duplication limit includes the terminating instruction and allows exactly 20 encoded bytes.
  - **Whole-function replay:** add `--phases` to the trace command below. It captures the post-lowering sweep entries, layout entry and layout result. The simulator starts from the first stream, uses recorded encoder lengths and checks each transition against the next snapshot. It compares tuple fields, operands, branch destinations and ordered unconditional references by position because C2 reuses freed addresses. The first discrepancy stops verification; the JSONL remains available. Run `python3 scripts/vc6_optimizer.py path/to/1.jsonl path/to/2.jsonl` for an offline comparison grouped by sweep and layout. Tuple numbers are local to each trace. The `.model.json` files contain predicted decisions; the snapshots verify phase boundaries, not every internal decision. Coverage is limited to the modeled `/O2` paths. Size-mode complementary branches, full register alias analysis and tail-call conversion are outside this model.
- **Tracing SP4:** from `decomp/`, run `python3 scripts/vc6_trace.py candidate.cpp --target ShineEng --va 0x... --out /tmp/opencode/new-trace`. Supply additional sources and `--top N` to trace the best N unique source texts. This requires GDB with Python and wibo, checks the bundled `c2.dll` hash, and defaults to `/nologo /c /O2 /G5 /GX /EHc-`. Use `--flags '/nologo /c /O2 /G5 /GX'` for a unit built without `/EHc-`. The override replaces the entire flag list for both compiles. The output directory must be new. It holds `ranking.json` with flags, the selected sources and JSONL traces. Each `function` event starts a new zero-based tuple numbering; `-1` means a pointer outside the original list. `--min-tuples N` filters by function size in tuples, not VA. The VA selects the object body for ranking and checking the traced compile.
  - `initial` and `order` list `[jump, predecessor]` before optimization and at the first pair of each observed anchor round. `pair`, `size` and `merge` show attempted pairs, cutoff tests and survivors. `--watch N` instead traces writes to tuple N's `prev` and range removals. The two modes share the x86 limit of four hardware breakpoints.
  - **Tuple replay:** select a label number from an `order` event and rerun with `--model-label N` in a fresh directory. This mode uses the size breakpoint slot to capture each instruction length returned by the SP4 encoder at `0x1073067a`. It snapshots the live stream at the first pair for N, replays that label pass in [`vc6_cross_jump.py`](scripts/vc6_cross_jump.py), and checks the pair order, incoming credits, length queries, merge boundaries, survivors and stored credits against GDB. The `.model.json` file includes predicted cutoff scores. A mismatch fails the run and preserves the `.jsonl` trace.
  - `vc6_trace.replay(events, order=...)` accepts a permutation of the snapshot's unconditional references. It compares tuples backwards, skips labels and markers, and recomputes suffixes after every retarget and deletion. Under `/O2`, a boundary (`jmp` or return) before the anchor's matching suffix can force a swap when the candidate lacks one. If a size test fails, C2 can instead split at a saved internal jump. The model uses measured instruction lengths or those of the matching counterpart, and raises an error if a required length is unknown. It models a single label pass, not earlier fallthrough rewrites or final layout. `simulate(order, lengths)` remains a lightweight estimate for fixed suffix lengths only.
  - For offline experiments, run Python with `PYTHONPATH=scripts` from `decomp/`. Load `events = [json.loads(line) for line in path.read_text().splitlines()]` from a `.jsonl` trace. Call `vc6_trace.replay(events)` to verify the recorded order first, then copy `next(e["order"] for e in events if e["event"] == "snapshot")` and permute it. For a proposed order only, `lengths={tuple_id: byte_count}` supplies missing instruction widths without replacing measured values.
  - **SP4 operand comparison:** `0x1072f899` skips kind 11 memory effects in operand lists. Kind 10 still occupies a list position, but the dispatch at `0x1072f940` accepts it after kind and type checks regardless of the symbol pointer (`0x1072fa10`). Comparing all symbol pointers rejects equal call tails. Memory operands compare base symbol, displacement, masked address flags and recursive base/index operands.
- **`pass_merge_return_tails`** (`c2/lower/pass_merge_return_tails.c:24`): gated on `g_opt_favor_speed == 0` (`/O1`/`/Os` only; inactive under `/O2`).
- **`block_mover`** (`c2/postopt/block_mover.c`):
  - **Pass 1** is the only late pass that can split a contiguous block or loop: for an unconditional `jmp L` (`pcVar3`) followed by label `first`, where `L` appears later and `L->prev` (`last`) is an unconditional `jmp`/`ret`, it moves `[first..last]` right after the **first** unconditional `jmp`/`ret` after `L`, deletes `pcVar3`, and resumes scanning at `local_10 = first` (skipping the moved-over prefix).
  - **Pass 2** splices a single basic block `L` if it has no fall-through predecessor and no internal labels; otherwise it clones blocks **`<= 20 B`** under `/O2` (`<= 2 B` under `/O1`).
  - A C++ EH epilogue restoring `fs:[0]`, popping 3 callee-saved registers (`edi`, `esi`, `ebx`), restoring `esp`/`ebp`, and executing `ret 4` is **19 B (`<= 20 B`)** — so unmerged `return` sites each receive a cloned epilogue under `/O2`.

---

## Stack Frame Packing & Variable Lowering

- **`pack_stack_slots` / `sort_stack_slots_by_density` / `order_stack_object`** (`c2/frame/`):
  - `vc6_trace.py --frame` captures SP4's packed slots at both exits of
    `pack_stack_slots`, including object order, reference counts, conflicts,
    compiler temporaries and assigned offsets. For frames without parameters
    it checks the observed membership and slot order against `pack_locals`.
    A new member can grow an existing slot up to twice its previous size.
    Test interference in both directions. The density threshold uses the sum
    of slot sizes before frame alignment. Parameter reuse and final aligned
    offsets are recorded but excluded from replay.
  - Under `/O2`, SP4 orders stack objects by `(size asc, refs desc, order of reaching final count)`. `order_stack_object` moves an updated object past strictly lower counts of the same size. With unit increments the last access breaks ties. VC6 greedily packs non-interfering locals by scanning slots **backwards**, and for frames `> 0x80` B runs an **unstable mid-pivot quicksort** by `(refs * 1000) / size`.
  - `vc6_trace.py --frame-refs` records direct operands as `[object index, tuple ordinal, line field, src/dst]`. `vc6_frame.py TRACE --start RESERVED_BYTES` verifies counts, ordering, packing and offsets before simulating changes. It assumes four-byte default alignment, EBP locals without parameter reuse and unchanged interference. `--change INDEX:DELTA` repeats the last access or removes trailing accesses; `--want INDEX:OFFSET` searches additional unit edits. Recompile to verify any prediction.
  - **Inspecting density ties in VC6 SP4:** in the `c2.dll` build loaded at `0x10700000`, break at `0x10744416` before the sort and `0x1074441b` after it. Save `EDX + 1` at the first breakpoint as the exclusive upper bound; `ECX` is the first index. Read the slot array through the pointer at `0x1079f228`. Each 20-byte record holds the size at `+8` and reference count at `+12`. Compare the ordered records before trusting the final frame offsets. A 12-byte vector with 30 references ties a 4-byte counter with 10; removing one three-component copy drops the vector to 27 and can move both slots. These addresses are build-specific.
  - **FPO parameter-slot reuse retry** (`c2/frame/pack_stack_slots.c`): when `fpo_or_aligned != 0`, at least one local packed into a parameter slot (`local_c > 0`), and total local bytes exceed `0x6f`, `pack_stack_slots` discards all slots and repacks locals without reusing parameter slots.
  - **Pre-`cross_jump` ref counts & `late_stack_temp_forwarding`** (`c2/frame/count_stack_object_references.c`, `c2/sched/late_stack_temp_forwarding.c`, `c2/driver/compile_functions.c:275-320`): `count_stack_object_references` counts unweighted `+1` per src/dst operand *before* `jump_optimize`/`cross_jump` and `late_stack_temp_forwarding`. Stores duplicated across converging paths (which `cross_jump` later merges back to 1 store with 0 extra bytes) increase `order_stack_object` / `sort_stack_slots_by_density` ref counts; similarly, single-def/single-use `cls == 3` temps forwarded by `late_stack_temp_forwarding` still contributed refs during frame packing.
    - Verified example: `CIdealWorld::StepBotNavigationPath` (`0x100d2a20`) — initializing `down = -64; up = 18;` on the 3 non-`break` paths of `if (path.cursor > 0)` lifts `_up` from 6 → 8 pre-`cross_jump` refs so it packs ahead of `_obstacle` (7) and sorts at `[ebp-0x70]` between `_radius` (8) and `_step` (8).
  - **User local (`cls == 4`) vs anonymous `$T` parameter temp (`cls == 3`) packing + `CopyPosition`/`ScaleVelocity` x87 order**: staging an expression into a local (`float sq = ...; InverseLength(sq);`) changes its `pack_stack_slots` slot selection relative to anonymous `$T` temps, and splitting a fused vector scale into `CopyPosition` + `ScaleVelocity` matches `fld st(0); fmul` vs `fld mem; fmul st,st(1)`.
    - Example: `AICallback_OTHER_Deviation_Think` (`0x100ac8a0`) uses a named squared length in `NormalizeProjectileDirection` and separate copy and scale operations.
  - Caveat: `MSVC6-tooling`'s `frameorder.rs` and `c2-od-frame-*` model `/Od` name-hash frames, **not** `/O2` `pack_stack_slots`.
- **Block-scoped vs function-scoped arrays**: non-overlapping block-scoped buffers can share stack slots. Check scope and exception flags together (`c2/frame/pack_stack_slots.c`, SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/world_frame.cpp`, `0x20058370`). With `right[3]` in the enclosing `try` block, `--frame-refs` shows conflicts with both timer reads' unsigned conversion temporaries. Scoping the vector to the call and three subtractions drops its reference count from eight to four. With `/GX` alone it then shares the first timer's low-word slot (`sub esp,0x1c8`); adding `/EHsc-` gives the catch parameter a separate slot and packs both final timer conversion temporaries with the vector at `[ebp-0x2c]` (`sub esp,0x1cc`).
- **Scheduling around an intrinsic clear** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/world_frame.cpp`, `0x20058370`): the order of independent stores after `memset` can change which loads precede `rep stosd`. Assigning viewport X, width, height, Y starts the Y subtraction in DX before the clear. Assigning X, height, Y, width loads width into DX before the clear and starts Y in CX afterwards. Both variants read height once as a full DWORD for the short store and subtraction.
  - Verified example: `mfOpen` (`0x2007b0d0`) matches `sub esp, 0x1f0` only when `sub[64]`, `FindDataA fd` (`0x118`), and `stem[128]` are function-scoped.
- **Narrowing struct-field stores**: assigning `pfd.color = (uchar)cvar->integer_value;` directly emits an 8-bit load (`mov cl, byte ptr [reg+0x10]`), whereas staging through a local `int c = cvar->integer_value; pfd.color = c;` emits a 32-bit load followed by a low-byte store (`mov eax, [reg+0x10]; mov [ebp-0x2f], al`).
  - Verified example: `OGLRenderer::InitializeWindowsOpenGLContext` (`0x2005aea0`, `src/RendOGL/gl_driver.cpp`).
- **Stack probes (`__chkstk`)**: frames `>= 4096 B` emit a call to `__chkstk` (`0x2008b680` in `RendOGL.dll`, 47 B from VC98 SP6 `msvcrt.lib`).

---

## Register Allocation, `/G5` Scheduling & x87

- **Preserve accumulator identity when extracting an inline helper.**
  In two SP4 `/O2 /G5 /GX` callers, moving three signed-byte clamps into
  an inline helper with `float&` parameters preserved the original bytes.
  Changing only those parameters to `float` added 34 bytes to each caller.
  Check both forms when the helper modifies its arguments before conversion.

- **Unused declarations in shared headers can change instruction order.**
  With SP4 `/O2 /G5 /GX`, inserting an unused seven-value enum before a
  class declaration swapped two loads in an otherwise unchanged function.
  A separate `/EHc-` test changed eight instruction bytes after adding
  just a function prototype to a transitive include. Removing each
  declaration restored the match. Limit new includes to their users and
  recheck all dependent units, even when layouts and inline bodies agree.

- **Paired induction variables in reverse copies** (SP4 `/O2 /G5 /GX /Ob2`,
  `src/RendOGL/wip/curve_mesh_wip.cpp`, `0x2004d330`). In the final
  transpose, decrementing the reverse index before incrementing the
  forward index in both loops, and initializing `k` before `j` in the
  row swap, reproduces the DLL's `dec ecx; inc ebx` at `+0x72b`.
  Putting the forward index first in all three comma expressions emits
  `inc ebx; dec eax` at the same function size. Both drafts spill the
  reverse index at `[ebp-0x14]`; the DLL uses `[ebp-0x2c]`. Structural
  comparison hides this remaining displacement difference.

- **An inline pointer temporary can affect global loop traffic** (SP4
  `/O2 /G5 /GX /Ob2`, `src/RendOGL/wip/spark_line_wip.cpp`, `0x20007fb0`).
  With the heat accumulator initialized before the heat step, `uint* dst`
  followed by `*dst ^= word` gives 728 bytes and updates the global index
  inside the loop. Substituting the address expression directly into the
  compound assignment gives 713 bytes. With that direct form, initializing
  the heat step first gives 726 bytes and reproduces the index write-back
  after the loop, but loses the two-byte `mov edi,edx` in the heat setup.

- **Neighbor pointer declaration order** (SP4 `/O2 /G5 /GX /Ob2`,
  `src/RendOGL/curve_normals.cpp`, `0x2004cc80`). Declaring `here`
  before `next` schedules `add ecx,0xc` before `inc edx` at `+0x37e`.
  Reversing just those declarations swaps the instructions (four differing
  bytes). Removing the unused face tally's initialization and increment
  affects much more: 1,097 instead of 1,098 bytes, first difference
  at `+0xfc`, even though the matched loop emits no tally increment.
  An unused implicit `this` can also change the result. The `__stdcall`
  version matched with a separate `int count`; changing to a `CTess`
  member reversed the `fld` and `fmul` memory operands at `+0x30d`
  (four bytes). Reusing `x` for the tally after its last coordinate use
  restores the original order. Check callers for `ECX` setup even when
  the callee never reads `this` and the stack cleanup is identical.

- **Inlining a switch at two call sites** (SP4 `/O2 /G5 /GX`,
  `src/RendOGL/wip/window_mode_wip.cpp`, `0x2007a720`). Marking the
  local `LogCDSError` helper `inline` produces two dispatches with separate
  seven-entry jump tables after the handlers. Explicit duplication and
  `__forceinline` gave the same score. Include the alignment and both
  tables when comparing the COFF contribution.

- **Grouping three products on x87** (SP4 `/O2 /G5`,
  `src/RendOGL/math_util.cpp`, `InvertMatrix4x4` at `0x20002230`).
  For the last two affine translation components, `A + (B + C)` makes
  VC6 add the two memory-backed products before consuming the live x87
  term `A`. Permuting a flat sum left 22 bytes different even with the
  correct 0xa8 frame and 1,354-byte length. Check the `faddp` boundaries
  as well as the operand loads: regrouping can change rounding.

- **Indexed bucket reads and writes** (SP4 `/O2 /G5`,
  `src/RendOGL/poly_blend_anim.cpp`, `0x20030670`). Repeating the
  `layer_idx * 32 + b` subscript lets C2 maintain two induction variables:
  the layer offset advances by 32 elements and the read pointer by 128
  bytes. Binding a reference to the slot for all three accesses shrinks
  the 881-byte function to 852 bytes. In a separate control, dropping
  `volatile` from the two vertex-count reads yields 866 bytes.

- **Partial color copies and x87 spills** (SP4 `/O2 /G5 /GX /Ob2`,
  `src/RendOGL/wip/poly_blend_sprite_wip.cpp`, `0x2002f6d0`). With
  four byte-to-float conversions, scalar stores for red/green and an
  intrinsic 8-byte `memcpy` for blue/alpha let the first pair stay on
  the x87 stack while the second pair round-trips through stack slots
  and EAX. A 16-byte `memcpy` spills all four. Reading the stored RGB
  channels through a volatile reference also moves the independent
  `mov edi,3f800000h` past the conversions; the draft still differs there.

- **Inline array growth** (SP4 `/O2 /G5 /GX /Ob2`, `terrain_tree.cpp`,
  `0x20025920`). With a correctly typed array member, saving its count
  and calling `Grow(1)` matches all 405 bytes. Using `AddOne()` to wrap
  the same operations also emits 405 bytes but changes 67 masked bytes.
  When testing an inlined container method, vary which side of the inline
  boundary saves the old index.

- **Loop counter initialization order** (SP4 `/O2 /G5 /GX /Ob2`,
  `src/RendOGL/effector_draw.cpp`, `0x20072930`). Moving `int count = 0`
  from before `verts` to after the `base_idx` pointer subtraction changes
  the base register from EBP to EBX and schedules `sar edx,4` before
  `xor ecx,ecx`. The 624-byte range still has the same length and both
  switch tables stay in place. Try moving an independent accumulator
  initializer across the pointer arithmetic when only the loop setup differs.

- **Repeated sign extensions across branches** (SP4 `/O2 /G5 /GX`,
  `src/RendOGL/bmp.cpp`, `0x200895f0`). Three direct reads of
  `*(short*)(data + 28)` produce a single `movsx` and a four-byte
  spill at `+0xb8`. Binding a `const short&` for just the 24- and
  32-bit tests keeps the indexed test separate. `vc6_trace.py --colors`
  shows one sign-extending load before register rewrite in the first
  case and three in the second. The latter emits `movsx` at `+0xa7`,
  `+0x303` and `+0x3ad` and matches all 1,093 bytes. Using a separate
  pointer to the DIB header (`data + 14`) for those two tests also works.

- **Identical updates in both arms of an `if`** (SP4 `/O2 /G5 /GX`,
  `src/RendOGL/wip/font_wrap_wip.cpp`). Moving `line++` and
  `*line_ptr++ = &buffer[out_pos]` from immediately before the space
  test into both arms grows `WrapFontTextFromCurrentCursor` from 709 to
  737 bytes and `MeasureAndWrapFontText` from 807 to 839 bytes. The
  original functions store the pointer before the branch and increment
  the two counters in each arm. Check the placement of each operation
  separately when reconstructing a shared prefix.

- **Scheduling a stream argument under `/G5`** (SP4 `/O2 /G5 /GX`,
  `src/RendOGL/resource_open.cpp`, `0x200851b0`). With an ordinary
  `fseek(slot->file, offset, 0)`, C2 loads the stream before pushing zero
  and the offset. Reading it through a `void* volatile&` keeps that load
  after both pushes, at `+0x1da`, without changing the 856-byte size.
  Pass `slot->file` directly to the following `fread`. Staging that
  second pointer in a local preassigns EAX before local coloring.

- **A size calculation can shift scratch registers across calls** (SP4
  `/O2 /G5 /GX`, `include/ogl_array.h`, `OGLTArray::InitializeSized`).
  `vc6_trace.py --local` on `OpenResourceFile` shows the scaled `lea`
  for `size * sizeof(T)` taking EAX through local rotation, leaving
  ECX next. With `int bytes = count * sizeof(T)` the `lea` destination
  is already EAX at local coloring entry. The allocator dispatch uses
  EDX and the next rotation starts at EAX. This yields EAX for `fseek`,
  ECX for `fread` and EDX for the disk record address. With direct
  `fread` arguments, either change alone (member `count` or `bytes`
  local) leaves six differing bytes. The same four-way test gave 22
  differences in `CopyTextureLayerDeep` (`0x200409a0`) and 599 in
  `LoadSmdBonesRecord11c` (`0x200143b0`, `/Ob2`) unless both changes
  were present. All three match with both.

- **Reusing a stride across pointer stores** (SP4 `/O2 /G5`,
  `src/RendOGL/nvidia_buffers.cpp`, `0x2006f230`). With an ordinary
  global `int`, C2 keeps `(limit + 2) * 16` across stores through a
  pointer into a global pointer array. A local copy for the earlier
  buffer layout and a `const volatile int&` for the two loop reads
  reproduce the independent loads at `+0x31b` and `+0x339` (863 bytes
  versus 851 with ordinary reads). The qualifier models observed loads;
  the binary alone cannot establish the original declaration.

- **Immediate byte stores after register reuse** (SP4 `/O2 /G5 /GX`):
  when a zeroed register supplies several initializers, moving two `bool`
  initializers past a vector copy that reuses that register can change both
  stores from `mov byte ptr [...],cl` to `mov byte ptr [...],0`. The final
  `/G5` schedule can still place both stores before the copy. Check source
  order across the register's first overwrite even if the stores appear
  adjacent to the zeroing instruction. See `test_aim_profile_unpadded`.

- **Scalar locals versus fixed-index arrays** (SP4 `/O2 /G5 /GX /Ob2`,
  `src/RendOGL/patch_facets.cpp`, `0x20033190`). Four border indices
  and four adjustment flags as separate `int` locals match. Changing
  just the flags to `int[4]` with constant subscripts changes 33 bytes;
  using arrays for both groups changes 48. All three builds are 1445
  bytes. Before chasing stack offsets, check branch destinations: here
  two quad failures exit the inner loop, and changing those exits to
  `continue` also moves an outer-index reload away from the loop head.

- **Returning zero from an inline vector normalization helper** (SP4
  `/O2 /G5 /GX /Ob2`, `src/RendOGL/patch_bevel.cpp`, `0x20033b10`).
  `if (length == 0) return 0;` emits `fstp st(0); fld [zero]` and a
  jump to the caller's threshold comparison. Returning `length` on that
  branch lets C2 retain the square root on the x87 stack instead, saving
  ten bytes at each of two call sites (2352 vs 2372 bytes). Check the
  zero-length return expression when the nonzero scaling code matches.

- **Duplicating an x87 value for comparison** (SP4 `/O2 /G5 /GX /Ob2`,
  `src/RendOGL/patch_base_winding.cpp`, `0x20035850`). With a `double`
  initialized from `(float)fabs(input)`, an inline `Greater(float, float)`
  comparison and a repeated `(float)fabs(input)` on the winning branch,
  C2 emits one `fabs`, then `fld st(0); fcomp [max]`, preserving the
  original value for the store. Changing just the local to `float` or
  assigning the local on the winning branch removes two bytes (739 vs
  741). Comparing the double directly instead adds two bytes. Check the
  conversion at the inline argument as well as the local's type.
- **Dot-product scheduling across initializers** (same flags,
  `src/RendOGL/patch_trace.cpp`, `0x20034fb0`). Keeping the plane pointer
  before the count and parenthesizing the complete `offset` and `d1`
  initializers reproduces the x87 load order for both endpoints. Sweeping
  the order of the three product terms alone left the wrong loads at
  +0x63. Check the generated order even for equal-length variants.
- **Indexed output pointers and loop scope interact** (same flags,
  `src/RendOGL/patch_trace.cpp`, `0x20035520`). Taking `&sides[i]`
  before `&pc->planes[i]` and declaring the later border index `j` once
  at function scope gives `add esi,4; add ecx,18h` at +0xec. Moving `j`
  into the later loops changes 23 bytes starting at +0x7b, inside the
  earlier plane loop. Replacing the output pointer with direct indexed
  stores alone changes register allocation from +0x0b. Test these
  changes together when matching parallel array traversals.

- **A preserved ECX can identify a member call** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/smd_shadow_batch.cpp`, `0x20019420`). The caller reads `[ecx+0x18]` and leaves ECX intact through a two-argument call. Both `__thiscall` and a static `__stdcall` callee can end in `ret 8`. Declaring the latter freed ECX and changed the caller from 186 to 179 bytes (111 differences). With the member call restored, replacing the inline vertex-count getter with a direct read changed only three bytes, starting at the reload after the call (`+0x6c`).

- **Loop update placement can affect the preceding loop** (SP4 `/O2 /G5`, `src/RendOGL/palette_red.cpp`, `0x2008af80`). Moving `--i` and `first = 0` from opposite ends of the reverse loop body into its `for` header changed the 449-byte function to 443 bytes, with 253 masked differences beginning at `+0x9`. Moving only the forward updates into its header kept the size and changed 25 bytes. Initializing `first` before the distance and pointer setup instead of immediately before the forward scan changed 20 bytes.

- **Vector macros versus inline functions** (VC6 RTM and SP4, `/O2 /G5 /Ob2`):
  in `src/ShineMap/winding.inl`, replacing the `Dot` expression macro with
  an inline function taking two `float*` arguments changes the last component's
  `fld`/`fmul` operand order in `ClassifyWindingAgainstPlane` (v50 `00450fa0`,
  v51 `0046cd20`). Both bodies remain 153 bytes; check offsets `+0x2a..2d`.
  In `ClipWindingInPlace` (v50 `00450c30`, v51 `0046c9b0`), staging
  `dot = Dot(normal, w->p[i]); dot -= dist;` instead of subtracting in the
  same expression reverses the Y product's `fld` and `fmul` operands at
  `+0x45` without an intervening store. The 870-byte body otherwise matches.

- **A local pointer before a virtual call can change register allocation in the catch block** (SP4 `/O2 /G5 /GX /Ob2 /EHsc-`, `src/RendOGL/portal_leading.cpp`, `0x2004b3a0`). Passing `(int)&groups[i]` directly versus assigning `group = &groups[i]` and passing `(int)group` produced two 661-byte bodies. The local reproduced both the scaled address calculation and the registers used to rethrow `char*` at `+0x22b`, eliminating 23 differing bytes.

- **Pointer increments in a `for` header** (SP4 `/O2 /G5 /GX`, `src/RendOGL/fan_3d_batch.cpp`, `0x20028f60`). Moving just `src++` from the increment list to the end of each copy loop changes 221 bytes without changing the 968-byte size. Deriving the interleaved field pointers from the global write pointer instead of the local `dst` adds eight bytes even with the increments in the header.

- **Check global store order after a masked match** (SP4 `/O2 /G5`, `src/RendOGL/palette_green.cpp`, `0x2008b150`). The forward initialization order affects register allocation at the reverse loop. Initializing the map pointers last and computing the reverse index first gave a masked match, but `green = red; blue = green;` reversed six pairs of absolute stores. `green = blue = red;` reproduced the target order in both passes. All 12 operand differences were hidden by relocation masking.

- **An inline delete helper can leave a nested cleanup out of line** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/hw_effector_section.cpp`, `0x20058f80`). `ReleasePass(pass)` and direct `delete pass; pass = 0;` both inline the pass destructor and its explicit `entries.Free()`. Only the helper path calls the array cleanup at `0x20013200` for the member destructor. Direct deletion at both sites gives 856 bytes, the helper at both gives 836, and the helper for `DeclareVProgram` alone matches all 852 including the switch table.

- **Two reads of the same count can avoid a spill** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/hw_effector_layer.cpp`, `0x20058de0`). Initialize `index` and `old_count` separately from `pass->entries.count` before resizing. VC6 emits one load, computes the 60-byte entry offset for `memset`, then recomputes it for the entry pointer. Reusing `index` or initializing `old_count = index` keeps the offset live across `rep stos`, grows the stack reservation from `0x14` to `0x18`, and changes 299 bytes (412 vs 410).

- **Vector assignment and pointer reuse can jointly trigger a spill** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/wip/smd_shadow_batch_wip.cpp`, `0x20019420`). With the model cached for both lookup and skinning, assigning the 12-byte `OGLVec3` as a unit spills the old index count to `[esp+0x10]` and produces 190 bytes. Three component assignments produce 179 bytes. Reading the model global again for the call gives 186 and 176 bytes respectively. The 186-byte variant matches the target length but misses its spill.

- **A float temporary can change scheduling without adding a store** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/water_phong_lut.cpp`, `0x20005b60`). Staging `slope * (pi/2)` in `float numerator` keeps the product on the x87 stack and schedules `fdivp` before the `phong_range` byte load at +0x99. Inlining the product reverses those instructions (eight differing bytes, same 356-byte size). Earlier in this loop, initializing two floats independently from one `double raw` leaves one copy on the x87 stack and emits `fst` and a single-precision reload for the sign test.

- **Inline count access and pointer deletion interact** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/terrain_dtor.cpp`, `0x20023ae0`). The sector loop matches with `i < sectors.Count()` and `delete sectors[i]`. Reading `.count` directly, adding an explicit null guard, or making both changes gives 215 differing bytes at the same 595-byte size. Test these choices together when the saved-register order changes around a deletion loop.

- **Reusing row offsets across loops** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/terrain_smooth.cpp`, `0x200244f0`). Declaring `r0`, `r1`, `r2` once before the loops matches both 3×3 passes. Giving each pass separate row locals changes only the SIB at +0x14f: the reverse pass emits `lea ebx,[eax+esi]` instead of `[esi+eax]`. Swapping the source operands of `r2 + x` alone had no effect. Keep the column addition in the subscripts; including it in the row initializers changes register allocation throughout the function.

- **Pointer temporaries can delay argument setup** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/mesh_normals.cpp`, `0x20072510`). Repeating `mesh->normals[i * 4 + component]` lets VC6 form and push the endpoint address before the first x87 multiply. Factoring out `float* n = mesh->normals + i * 4` delays the address calculation from +0x8d to +0xb0, after the third normal load. Both forms use a single normal base load and produce 226 bytes.

- **Pointer/count declaration order can affect later indexed loads** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/terrain_test.cpp`, `0x20028680`). Initializing the plane pointer before the count matches. Moving just the count first swaps the base and index in five scale-one SIB bytes starting at +0x35c in the final plane copy. Independently, using `point[2]` directly in the first dot product instead of a local `float point_z` swaps `fld` and `fmul` memory operands (+0x13e and +0x141). Both variants keep the 1,029-byte size.

- **Parentheses around a complete initializer can affect scheduling.** In `src/RendOGL/bsp_grid.cpp` (`0x2000fca0`, SP4 `/O2 /G5 /GX /Ob2`), `double aligned = (step * floor(...));` followed by assignment to a float array emits `add esp,8; fst [edi]` at +0xa5. Removing only the outer parentheses reverses those instructions (five differing bytes). Replacing the parentheses with spaces also gives the reversed order; removing spaces around `*` while keeping the parentheses still matches. Check this before simplifying an x87 expression near call cleanup.

- **Parallel row offsets in nested loops** (SP4 `/O2 /G5 /GX /Ob2`): in `src/RendOGL/terrain_alpha.cpp` (`0x20077f10`), indexing by `x * 33 + y` and `(x + step) * 33 + y` makes VC6 test the byte offset against `0x1080` instead of testing `x` against 32. Keeping `delta = step * 33`, initializing `row1 = delta` and `row0 = 0`, then advancing `row1`, `row0`, `x` in that order reproduces the 866-byte loop function. Swapping just the row increments changes four bytes. Repeating `step * 33` in the initializer instead of using `delta` changes code starting at +0x11.

- **x87 return values from `extern "C"` calls** (VC6 SP4 `/O2 /G5`): With `/GX`, a `float` result assigned to a local and immediately compared against a memory operand can compile directly to `fcomp`. Appending `/EHc-` removes the assumption that C-linkage calls cannot throw and can retain an `fst` to the local before the same `fcomp`. The comparison still uses `st(0)`. Check exception flags before changing the local's qualifiers.

- **Scale-one indexed loads** (`/O2 /G5`): Reusing an earlier loop counter versus declaring a fresh `int` in the loop initializer can exchange the base and index fields of the x86 SIB byte while preserving both register assignments. For `[base + index + displacement]` mismatches, test the counter lifetime as well as operand order.

- **An explicit byte offset can recover a spilled loop variable** (SP4
  `/O2 /G5 /GX /Ob2`, `src/RendOGL/program_lifetime.cpp`, `0x200817f0`).
  Two consecutive indexed `Clear()` loops with `Count()` compile to
  473 bytes. In the first loop, initializing a byte offset inside the
  positive-count guard and advancing it by `sizeof(OGLProgramParameter)`
  after `++i` gives the original 475 bytes. The first loop loads the
  array base then reloads the offset from `[esp+0x10]`; the second
  loop keeps its implicit offset in EBX. A guarded `do` loop with
  ordinary indexing alone still produces 473 bytes.
- **Staging a virtual call argument can eliminate a receiver copy**
  (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/viewport.cpp`, `0x20049c30`).
  With the rectangle declared before the color array, staging the border
  texture path in `char* path` loads it into EAX and keeps `this` in ECX
  through the first call. Passing the field directly uses ECX for the
  path and restores `this` from ESI before calling slot `+0xac`.
- **An inlined count accessor can change register allocation inside a
  nested destructor** (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/smd_cleanup.cpp`,
  `0x2001cc80`). With `#pragma inline_depth(3)` and an out-of-line
  track-array free, `tracks.Count()` puts the inner index in EDI and
  keeps zero in EBX. Direct `tracks.count` produces 281 bytes instead
  of 285. Removing the depth limit with `Count()` inlines the parameter
  array cleanup at `+0xa2` and grows the function to 308 bytes.
- **A variadic virtual call can prevent merging caller cleanups** (SP4
  `/O2 /G5 /GX /Ob2`, `src/RendOGL/script_files.cpp`, `0x200389d0`).
  After `fclose(fp)`, a virtual `__cdecl Fatal(format, size, path)`
  gives `add esp,4` at `+0x210`, then `add esp,0x10` after the call
  through slot `+0x40`. Calling a variadic function pointer in the same
  slot with an explicit receiver combines both into `add esp,0x14`.
- **A signed reference followed by an unsigned reference cast can
  preserve a DWORD load** (SP4 `/O2 /G5 /GX /EHsc-`,
  `src/RendOGL/renderer_effector.cpp`, `0x20049d90`). For an `int`
  argument, `(uchar)~flags` emits `mov al,[ebp+0xc]`. Binding
  `const int& word = flags` and using `(uchar)~(const uint&)word`
  gives `mov eax,[ebp+0xc]` at `+0x1b`, still followed by `not al`
  and two masks. A value cast to `uint` or a single reference
  leaves the byte load in place.
- **Taking a byte local's address can preserve a store after `toupper`**
  (SP4 `/O2 /G5 /GX /Ob2 /EHsc-`, `src/RendOGL/script_index.cpp`,
  `0x20038780`). Assigning the uppercase result through a local
  `uchar&` bound to the input byte makes VC6 store AL and reload the
  DWORD containing that byte before masking. Direct assignment masks
  EAX in place. The two extra references also move the byte's stack
  slot from `[ebp-0x38]` to `[ebp-0x18]`. The byte reference alone
  still schedules the EDX reload ahead of `mov ecx,esi`. A local union
  with an `int` word and a `uchar` byte, read as `(uchar)(const uint&)word`
  after writing the byte, puts the ECX copy first and masks ECX before
  EDX. This reproduces the six remaining bytes at `+0xfd..+0x108`.
  This is a little-endian VC6 reconstruction; the original declaration
  is unknown. Changing the shared `NameBucket` also changes the
  `EffectorFindScriptText` loop, so the union stays local to the indexer.
- **Duplicate switch exits can keep a counter in a register** (SP4
  `/O2 /G5 /GX /Ob2 /EHsc-`, `src/RendOGL/script_lookup.cpp`,
  `0x20039570`). Returning the null-terminated list from `case 2`
  immediately after `case 1` and repeating the two statements after
  the loop produces one shared exit. ESI holds the count across token
  calls, with a reload after `strcpy`, and EDI holds zero. A `goto`
  to the common exit from the last case instead keeps zero in ESI
  and reloads the count from the stack at the exit.
- **Re-indexing can avoid a register copy in an earlier loop** (SP4
  `/O2 /G5 /GX /Ob2`, `src/RendOGL/smd_events.cpp`, `0x2001f4d0`).
  With the selected action slot saved across the inlined `FrameTime`
  lookup, `param->value = param->default_value` through a local pointer
  emits `mov edi,[ebx+28h]; mov eax,edx; add eax,edi`. Indexing
  `action->parameters[i]` on both sides emits `mov eax,[ebx+28h]; add
  eax,edx`. Both forms load the array base once. The following slot scan
  also changes from an `add` to `lea eax,[ecx+edx]`.
- **An inlined parameter can reuse an earlier spill slot** (SP4
  `/O2 /G5 /GX /Ob2 /EHsc-`, `ParseSmdAnimationText`, `0x2001db40`).
  Passing the inner parser's cursor by value and taking `&body` inside
  the inline helper reuses `[ebp-0x20]`, previously the `strcpy`
  destination spill. A local `char* body = value` in the outer function
  takes `[ebp-0x2c]` and grows the frame from `0x28` to `0x2c`. Only
  eight bytes differ. Independently, replacing `int index = actions.count;
  action->index = index;` with a direct field copy keeps the smaller
  frame but changes the zero register from EDI to ESI and 240 bytes.

- **Common stores in both arms of a branch can move between the test
  and jump** (SP4 `/O2 /G5 /GX /Ob2 /EHsc-`, `SparksProcedureUpdateFrame`,
  `0x2000ae30`). Calling the same inline four-argument setup helper in
  each arm emits one set of stores. VC6 loads the variant byte at `+0xb8`,
  tests AL at `+0xc7`, stores pixels, width, heat and height, then branches
  at `+0xe9`. Writing the four assignments before the `if` instead changes
  32 bytes, including register choices in the catch handler.

- **Returning a constructed matrix can eliminate a stack copy** (SP4
  `/O2 /G5 /GX /Ob2`, `QuaternionToMatrix4x4Procedural`, `0x20021950`).
  Filling a named 64-byte matrix and returning it produces a `0x4c` frame
  and a final copy. Returning an inline constructor call with the nine
  rotation coefficients lets VC6 write to the caller's result buffer
  with a `0x18` frame. The latter reproduces the 282-byte length and
  spill space; the result pointer load and some x87 operands still differ.

- **A loop exit flag can disappear while preserving separate returns**
  (`UpdateTextureLayerAnimatedFrame`, `0x200407c0`). Recording a missing
  next frame in `bool ended`, breaking, and checking the flag inside the
  post-loop null check gives a direct branch from `+0x6d` to the entity
  update at `+0x7d`. The normal exit still tests the texture at `+0x72`.
  VC6 emits no flag storage. Moving the update and return into the loop
  shortens this 150-byte routine to 135 bytes.

- **A preincrement in the loop test can enable pivot hoisting** (SP4
  `/O2 /G5 /GX /Ob2`, `SortRenderKeyPointerPairs`, `0x2004c860`).
  `while (++left <= hi && CompareKey(left, lo) <= 0) {}` and its
  predecrement counterpart load the pivot once per scan, after the
  first bounds check. Moving just the pointer steps into `do` bodies
  makes the back edges repeat the pivot loads and shortens the function
  from 407 to 395 bytes. Check the targets of the loop branches when
  comparing these forms.

- **Repeated field access can move the induction pointer** (SP4
  `/O2 /G5 /GX /Ob2`, `SortAndRenderQueuedEffectors`, `0x2004bb30`).
  After `uint key = pair->key`, comparing `pair->key` with `previous`
  keeps EBX at the start of the eight-byte record. Comparing `key`
  instead biases EBX by four bytes: the key loads from `[ebx-4]` and
  the element from `[ebx]`. Both compile to 255 bytes and only load
  the key once. Check the initial relocation addend as well as the
  offsets in the loop.

- **An axis pointer's declaration can swap two loop updates** (SP4
  `/O2 /G5 /GX /Ob2`, `TransformPointBetweenFrames`, `0x2004b250`).
  Setting `float* toAxis = to->axis[i]` after the source dot product
  emits `add ecx,0xc; add eax,0xc` at `+0x5a`. Moving that declaration
  before the dot product reverses the two instructions, changing two
  bytes in an otherwise identical 157-byte function.

- **An explicit shift mask can survive on x86** (SP4 `/O2 /G5 /GX`,
  `ConfigureAndEnableGlLight`, `0x200604a0`). With `index += 0x4000`,
  `1u << index` emits `shl edx,cl` at `+0xc8` and matches 218 bytes.
  Writing `1u << (index & 31)` adds three bytes even though the CPU
  already uses only the low five bits. The original relies on the VC6
  x86 result for an oversized count; portable code must mask it.

- **Staged dot products can change x87 evaluation even with the same
  term order** (SP4 `/O2 /G5`, `ComputeVertexSpecularRgb`, `0x20042aa0`).
  Initializing a float with the first product and using two `+=` statements
  for each dot product matches 452 bytes. Collapsing only the sun/normal
  dot into a single expression gives 454 bytes; collapsing only the
  view/reflection dot gives 446. Keep the two accumulations separate
  when checking the normal loads and x87 stack order.

- **Explicit template arguments can avoid a VC6 front-end crash** (SP4
  `/O2 /G5 /GX /Ob2`, `gl_cleanup.cpp`). Deducing `T` in
  `ClearProgramRegistry(OGLTArray<T*>&)` from `OGLPixelShader::registry`
  triggers C1001 (`msc1.cpp`, line 1794). Spelling out `<OGLPixelShader>`
  and `<OGLVertexProgram>` at the calls lets VC6 inline both specializations
  and reproduce the two 86-byte cleanup loops.

- **A named float can reverse the x87 subtraction encoding** (SP4
  `/O2 /G5`, `GenerateVertDecayAlpha`, `0x200430e0`). In the second
  loop, `max_z - pos[2]` emits `fld [esp+0xc]; fsub [ebx+8]`.
  With `float z = pos[2]; max_z - z`, the same subtraction becomes
  `fld [ebx+8]; fsubr [esp+0xc]` at `+0x8d`. This accounts for six
  differing bytes at unchanged length, with no store for `z`.

- **Copying float bits for an inverse square root can preserve the original
  x87 value** (SP4 `/O2 /G5`, `AccumulatePointLightSpecularAlpha`,
  `0x20042840`). Taking `&len2` for the integer seed emits `fstp` and
  reloads the square for the half product. With `float inv = len2;`
  and the seed written through `*(uint*)&inv`, VC6 emits `fst [esp+0x2c]`
  at `+0x67` and reuses that slot for the seed. The squared distance
  stays on the x87 stack through the Newton step and radius comparison.

- **An in-place float/word union can avoid an extra square-root spill**
  (SP4 `/O2 /G5`, `DeformVerticesFromCenter`, `0x20043a70`). The
  original reuses `[esp+0x24]` for the squared length and the table-based
  root. Writing the computed bits directly into the union matches all
  324 bytes. Substituting `sq.f = FastSqrtRaw(sq.f)` in the nonzero
  arm produces 328 bytes even with forced inlining. Omitting the explicit
  `sq.f = 0.0f` on the zero path leaves one byte different at 324 bytes.

- **An array temporary can change which x87 products spill** (SP4
  `/O2 /G5`, `DeformVerticesAlongNormalsWaveWithTexcoords`, `0x200438d0`).
  Replacing separate `dx, dy, dz` with `float delta[3]` grows the frame
  from `0x10` to `0x18`. VC6 stores X and Y at `[esp+0x14]` and
  `[esp+0x18]` and keeps Z on the x87 stack. With the array, moving
  both pointer advances into the `for` update after `i++` cuts the
  difference from 76 to 15 bytes. Casting the first path's scale-times-
  sine product to `float` recovers the remaining load order. All eight
  combinations of these three edits produce 407 bytes.

- **Caching an array base across null entries changes loop setup** (SP4
  `/O2 /G5 /GX /EHsc-`, `DestroyAnimationResourceRegistry`, `0x200139f0`).
  Direct indexing reloads `registry.data` at the loop head, even with a
  guarded `do` loop (106 bytes). Loading `data` inside the guard and
  refreshing it after `delete data[i]; registry[i] = 0;` lets EAX carry
  the base across null entries and into `Free()`. VC6 emits a separate
  load on the empty path, matching the 113-byte original.

- **Naming a call result can change immediate subtraction** (SP4
  `/O2 /G5 /GX /Ob2`, `UpdateParticleSprayOncePerFrame`, `0x2002dc90`).
  `rand() - 16383` and `rand() + (-16383)` both emit `sub eax,0x3fff`.
  With `int sample = rand();` followed by `sample - 16383`, VC6 emits
  `add eax,0xffffc001` at `+0x51`. Both encodings take five bytes.

- **Case order in one switch can move shared code in another** (SP4
  `/O2 /G5`, `EvaluateEffectorWaveformAtInput`, `0x20042050`). Both
  eight-entry jump tables share the invalid-wave case. With that case
  first in both switches its diagnostic pointer is at `+0x1b2`.
  Placing it after two, four or six waveform cases in the second switch
  moves the pointer to `+0x3c` and both tables target `0x2004207a`
  for case zero. This removes 315 masked differences at unchanged
  length (1,032 bytes). The case order in the original source is unknown.

- **Naming a promoted argument can change later call registers** (SP4
  `/O2 /G5 /GX`, `FindSmdBoneByBaseName`, `0x20013fa0`). Passing
  `prefix[0]` directly to `toupper` makes `--local` choose ECX for
  `movsx` at tuple 64. With `int first = prefix[0]; toupper(first);`
  the destination is already EAX when local allocation starts. The
  next two choices for `_stricmp` become ECX and EDX, and VC6 moves
  the store of AL after both pushes. A `char` local retains the mismatch.

- **Reusing a double parameter can change prologue scheduling** (SP4
  `/O2 /G5`, `InterpolateProceduralSinCos`, `0x20023920`). With
  `degrees -= whole`, VC6 places `fld [esp+8]; fmul [10.0]` before
  `sub esp,0x20`. A separate `double frac = degrees - whole` puts the
  stack adjustment first and loads `[esp+0x28]`. Both versions use
  the same frame size and have identical instructions from `+0xd`.

- **An explicit float cast can change scheduling without a spill**
  (SP4 `/O2 /G5`, `RotateVertexTexcoords`, `0x200440f0`). Changing
  `float hs = s * 0.5f;` to `float hs = (float)(s * 0.5f);` moves
  `fadd st,st(1)` ahead of `add eax,ecx; xor ecx,ecx` at `+0x72`.
  The product stays on the x87 stack. Casting only the cosine product
  leaves the original five differences; casting both products also
  matches the 213-byte function.

- **Check both sides of an x87 branch when the total length matches**
  (SP4 `/O2 /G5`, `ComputeBatchVertexFogFactors`, `0x20044410`).
  `f = k * len * (vd * 0.5f)` leaves an extra `fxch` on the outside
  path, while the inside path folds a load into `fadd [esp+0xc]`.
  The two size changes cancel at 601 bytes. Reusing `len` with
  `len *= k; f = len * (vd * 0.5f);` alone gives 599 bytes. Reading
  `view_d` through `const volatile float&` in the inside sum alone gives
  603 bytes by separating `fld` and `faddp`. Together they match all
  601 bytes, with no intermediate store of the scaled length.

- **A volatile packed read can keep a load separate from XOR** (SP4
  `/O2 /G5 /GX /Ob2`, `ValidateGeneralCombinerProgram`, `0x20054460`).
  Comparing two 16-bit name bitfields emits `mov ebx,edi; xor ebx,[eax]`
  at `+0x143`. Testing `((global ^ local) & 0xffff) == 0` on the packed
  words gives the same instructions with `uint local` or `const uint&
  local`. Binding the stage word as `const volatile uint& local` gives
  `mov ebx,[eax]; xor ebx,edi`. The global word stays in EDI across the
  loop, and `test ebx,0xffff` still ignores the channel and flags.

- **A named local can preserve the register cursor across a field copy**
  (SP4 `/O2 /G5 /GX /Ob2 /EHsc-`, `OGLParticleSpray` copy constructor,
  `0x2002c5b0`). Both `active = source.active` and the two statements
  `int enabled = source.active; active = enabled;` copy through EAX.
  With the direct assignment, `--local` shows tuple 20 choosing EAX by
  rotation. With `enabled`, tuple 20 already has EAX on entry to local
  allocation. The scaled LEAs at tuples 24 and 26 consequently get EAX
  and ECX instead of ECX and EDX, matching all five differing bytes.
  Staging just the array capacity did not have this effect.

- **Field references in one expression can affect later x87 additions**
  (SP4 `/O2 /G5 /GX`, `AdvanceParticleMotion`, `0x2002d060`).
  In the first beam offset, assigning Y and Z through local `float&`
  references to `target.flY` and `target.flZ` changes the following
  right-vector addition. At `+0x1b5` and `+0x1c1`, VC6 now loads the
  target component first and adds the delta from memory. Reversing the
  operands in the second addition alone had no effect. `vc6_trace.py
  --x87` shows the ranked symbol pairs at tuples 105 and 107 changing
  from `(293,245)` and `(295,251)` to `(294,293)` and `(297,296)`.
  `--frame` gives identical offsets for all 15 objects in eight slots.
  The only four changed bytes are the two pairs of stack displacements.

- **A volatile array base can change the order of the two address
  loads** (SP4 `/O2 /G5 /GX /Ob2`, `LoadBspFogVolumes`, `0x2000f870`).
  With `&fog_volumes[i]` or `&fog_volumes.data[i]`, the loop at `+0x155`
  loads the running byte offset from `[esp+0x18]` into EBX and the array
  base from `[ebp+0x1dc]` into EAX. Binding `OGLBspFogVolume* const
  volatile& data = fog_volumes.data` and taking `&data[i]` loads the
  base into EBX first and the offset into EAX second. Both versions
  then use `add ebx,eax`. This changes nine bytes without adding a read
  or qualifying the elements, and matches all 1,057 bytes.

- **Reusing a copy length can cost a spill across a call** (SP4
  `/O2 /G5 /GX`, `MeasureAndWrapFontText`, `0x20045550`). After
  `strncpy(dst, src, i - start)`, `out_pos += i - start` followed by
  `buf[out_pos++] = 0` reuses the length. VC6 saves EAX to `[esp+0x44]`
  before the call and reloads it into EDX afterwards. Staging
  `end = out_pos + i`, writing `buf[end - start]` and advancing to
  `end - start + 1` keeps `start` live and emits `add edi,esi` and
  `sub edi,ebx` after the call. Changing only this newline path shrinks
  the draft from 817 to 812 bytes. The DLL also avoids the spill, but
  subtracts first and uses `lea` for the sum.

- **A volatile pointer parameter can delay an argument load past an
  intrinsic clear** (SP4 `/O2 /G5 /GX`). Both RendOGL font wrappers
  copy the input pointer to a local after clearing 40 pointers with
  `memset`. With `char* volatile input` (or `int* volatile text_ptr`)
  VC6 loads the argument immediately after `rep stosd`. Removing just
  the top-level qualifier moves the load into the register saves before
  the clear. Sizes stay at 754 and 812 bytes, but differences increase
  from 392 to 404 and 540 to 556 respectively. The qualifier affects
  the pointer itself; character reads remain ordinary. This reproduces
  the load timing without establishing the original source qualifiers.

- **An indexed read can change which loop variable stays in a register**
  (SP4 `/O2 /G5 /GX`, `WrapFontTextFromCurrentCursor`, `0x20045250`).
  In the guarded `do/while` draft, deriving the glyph from `text[i]`
  keeps the input pointer in EBX and spills the horizontal cursor. Using
  the already loaded character `c` instead gives EBX to the cursor.
  That one change shrinks the function from 764 to 735 bytes and raises
  the difference count from 471 to 603. Check both versions when the
  original keeps an input pointer live across calls inside a loop.

- **Separate bounds checks can change register allocation** (SP4
  `/O2 /G5 /GX /Ob2`, `DrawScaledFontGlyph`, `0x20045880`). Replacing
  `if (idx < 0 || idx >= font->metric_count) idx = 0;` with two identical
  assignments in `if` and `else if` arms puts the glyph index in ESI and
  the font pointer in EDI. The combined check swaps them. Both forms
  compile to 264 bytes; the first difference moves from `+0x1a` to `+0x30`
  with separate checks, reducing the total from 46 to 37 bytes.

- **A volatile member read can preserve the local register cursor** (SP4
  `/O2 /G5 /GX /Ob2`, `ValidateEffectorTextureSequenceLinks`, `0x200305c0`).
  With an ordinary layer pointer, `vc6_trace.py --local` assigns EAX at
  ordinal 31 for `texture_layers[j]`. At 47 the cursor starts at ECX,
  which holds the sequence, so the entity pointer gets EDX. Reading
  `slot->animation` through a `const volatile OGLTextureLayer*` leaves
  ordinal 31 already assigned EAX on entry to local allocation. The cursor
  still starts at EAX at 47, fixing `+0x4b` and `+0x53` without changing
  the number of memory reads. This is a code generation observation;
  the original source qualifiers are unknown.

- **Layout-preserving header edits can change unrelated instructions**
  (SP4 `/O2 /G5 /GX /Ob2`, `src/RendOGL/effector_draw.cpp`). Flattening
  `OGLRenderer::GLStrings` into four direct pointer fields preserves all
  offsets but changes two bytes at `DrawEffectorFogPass+0x21` and `+0x22`
  (`0x20073090`). The first color pointer sum changes from `add ecx,eax;
  push ecx` to `add eax,ecx; push eax`. This function never reads the GL
  strings. Rebuilding with just the nested declaration restored gives
  364/364 bytes again. Recheck all dependent units after layout edits.

- **Integer square sums can be reordered before lowering** (SP4 `/O2 /G5`,
  `src/RendOGL/wip/inv_cmap_wip.cpp`, `0x2008ac70`). In the palette
  builder, permuting the three terms leaves the same green, red, blue
  multiply order. At `0x10765b30` the three `0x16f` tuples have operand
  ranks 67072, 67040 and 65952 (symbol IDs 48, 47 and 13). The first two
  inputs are globals; blue is a local. Using the result global as the
  blue temporary instead gives IDs 49, 48 and 47 in blue, green, red
  order. The intermediate store disappears. This reproduces the original
  products, but changes the following register choices and grows the
  function from 784 to 788 bytes. Check the subsequent loads as well as
  the order of the multiplies.

- **File-local search state and reused bounds** (SP4 `/O2 /G5`,
  `src/RendOGL/palette_blue.cpp`, `0x2008b420`). Declaring just the
  lower bound, upper bound and starting bin `extern` instead of `static`
  shortens this 440-byte routine to 405 bytes. With file-local state,
  using separate upper and lower locals changes seven stack displacements.
  Loading `rgb` and decrementing it after initializing `dp` matches; folding
  the decrement into `rgb = g_blue_map - 1` changes 25 bytes from `+0xff`.

- **Loop bound and counter initialization order** (SP4 `/O2 /G5 /GX /Ob2`,
  `src/RendOGL/stencil_quads.cpp`, `0x200760e0`). Loading `reverse_count`
  before clearing the two `lit_counts` elements separately matches 433 bytes.
  Moving the load below those stores gives 420 bytes. Using intrinsic
  `memset` instead gives 433 bytes in either order, but changes three bytes:
  `test ecx,ecx` replaces `cmp ecx,eax` at `+0x74`, and the empty-loop
  branch retests the cleared counter instead of going straight to `glBegin`.

- **Earlier loops can change a later SIB byte** (SP4 `/O2 /G5`,
  `src/RendOGL/dds_texture.cpp`, `0x20059a10`). With indexed RGB
  conversion, the four-channel store at `+0x26a` uses `88 54 06 fc`
  (`[esi+eax-4]`). Advancing pointers by three and four bytes in both
  RGB loops changes only the SIB at `+0x26c` to `30` (`[eax+esi-4]`).
  Converting just one loop leaves `06`. Keep the pointers scoped to
  each channel count: sharing the count and pointers across the outer
  branch shortens this 653-byte function by ten bytes.

- **Global coloring, pressure splitting & reload hoisting** (`c2/regalloc/global_color_registers.c`, `score_live_ranges.c`, `build_live_ranges.c`, `insert_live_range_by_priority.c`, `choose_register_for_live_range.c`, `mark_register_pressure_splits.c`, `split_uncolourable_live_range.c`, `place_split_points_for_range.c`, `split_live_range_regions.c`, `hoist_candidate_reloads.c`, `insert_upward_exposed_reloads.c`):
  - Live ranges sort by `(priority desc, tie desc)` where `tie = tuple_ordinal`.
  - **A redundant loop guard can change register allocation in an earlier
    block.** In `src/RendOGL/particle_update.cpp` (`0x2002dc90`, SP4
    `/O2 /G5 /GX /Ob2`), bind a reference to the emitted count and
    compare the staged total against capacity. Adding `if (count > 0)`
    around `for (int i = 0; i < count; ++i)` drops the priority of `this`
    from 26 to 24. The entity pointer now wins the tie (52 versus 5),
    taking EBX and leaving EBP for `this`. Both versions emit 220 bytes
    with a single entry test for the spawn loop.
  - Priority weights by `1 << loop_depth`; neighbour preference adds `+weight * 100` for single-register neighbours.
  - `make_constant_candidate_operand.c` selects the hash bucket for a constant candidate using `fe->id % 64`.
  - When a live range cannot be colored across a high-pressure region, `place_split_points_for_range` inserts split markers and `hoist_candidate_reloads` hoists upward-exposed reloads to the nearest common dominator whenever the reload path is clear.
  - Explicit assignments on separate paths to a common label can prevent a live-range split and a hoisted reload. Example: the branches to `apply` in `AICallback_RL_Deviation_Think` (`0x100ab380`).
  - `vc6_trace.py --colors` records each SP4 chooser input (`0x1071afe6`), costs and choice (`0x10723551`), and the stream before physical rewrite (`0x1071ae3e`). Replay adds eligible preferences of positive-weight neighbours and `100 * weight` for each neighbour with a single legal register, then subtracts the current range's preferences. The first minimum signed cost in class order wins. Use the neighbour snapshot at selection time: subsequent splits can recycle range IDs.
- **Floating-point product order before x87 allocation** (SP4 `/O2 /G5 /GX`): for a ranked product (`0x16f`) of two direct local leaves (kind 2, symbol class 4), `compute_tree_cost_and_sort` orders the higher rank first. For these leaves `pack_expression_cost` gives `0x10000 | rol16((id >> 16) ^ (id & 0xffff), 5)` using the C2 symbol ID. Changing the IDs can reverse a multiply before the allocator sees it. Do not apply this rule to unranked operands, arbitrary expression trees or noncommutative operations.
  - `vc6_trace.py --x87` records `before_lowering` at `0x10765b30` with sources `[kind, rank, class, symbol ID]`, the register stream at first queue pruning (`0x1075d35d`), each stack fit result (`0x1075c9db`) and the stream after copy folding (`0x1075c975`). It checks ranked local products, descending `(priority, tie)` queue order, and the fit-test prefix after pruning nonpositive weights except spared ranges. A rescore can interrupt that prefix even after a successful fit. Fit outcomes are observed, not predicted. Functions bypassing the x87 allocator produce no event.
- **Local scratch register rotation under `/O2`** (`c2/regalloc/local_color_registers.c:32`, `select_local_register.c:25-60`, `assign_source_operand_registers.c`, `assign_destination_operand_registers.c`):
  - `vc6_trace.py --local` records the SP4 input at `0x10723b79` as `[ordinal, line field, opcode, sources, destinations]`. A `reg` there is already assigned. For `temp` destinations selected at `0x1072eb52`, replay checks the preference, occupied registers, conflicts, rotation cursor and binding at `0x1072ee00`. When no register is available the trace records the binding but does not predict pressure handling.
  - `g_local_rotation_cursor` resets to `g_local_register_order` (`eax, ecx, edx, ...`) **once per function** (not per basic block). Under `/O2` (`g_opt_favor_speed != 0`), local temps without a copy/`LEA`-base preference rotate round-robin across `{eax, ecx, edx}` (`id <= 3`) continuously in linear `fn->cfg` tuple order; only rotation-loop picks advance it (not `order_next` coalescing, global regalloc, or post-regalloc `split_memory_operands_g5` splits).
  - `select_local_register.c:36` only sets `order_next = base` for `LEA` when `scale == 1` and `disp == 0`; scaled `LEA`s (`[eax+eax*4]`) have no base preference and advance `g_local_rotation_cursor`.
  - Verified example: `CIdealWorld::FindBotPathToTargetList` (`0x100dbe50`) — adding/removing one temp before `+0x11a..+0x136` (where `edx` is held by `next`) shifts the `{eax, ecx}` cursor by 1, flipping `xor ecx, ecx; mov cl, [ebx+0xfd]` ↔ `xor eax, eax; mov al, [ebx+0xfd]`.
- **`/G5` instruction scheduler** (`c2/sched/sched_compute_priorities.c`, `sched_ready_insert.c`, `sched_select_cycle.c`, `sched_pick_unit_p5.c`, `sched_build_dependency_graph.c`, `sched_release_prologue_epilogue.c`, `sched_break_dep_by_displacement.c`, `sched_dynamic_priority.c`, `sched_flags_def_unused.c`, `sched_add_dest_deps.c`, `sched_new_node.c`, `stack_slot_aliased_symbols.c`):
  - **Non-emitting x87 markers count toward the 81-tuple window.** SP4 `sched_region_end` (`0x1072a7a8`, `fp_mode=0`) stops after index 80 or an earlier boundary. In `world_trace_brush.cpp` (`0x10129c00`, `/O2 /G5`), compare the tuple stream at `0x10765d46` with the graph in ECX at `0x1072a307`. Grouping each three-term dot product separately before adding its offset and using `float vFraction = v - floor(v)` gave nine `0x162` markers. `xor edx,edx` was node 81; `sub esi,eax` fell in the next window. Flattening both sums and using `h *= v - floor(v)` leaves six markers. The XOR, subtraction and dependent `mov eax,esi` now occupy nodes 78, 80 and 81 before scheduling, reproducing the DLL's order at `+0x49a`. Check upstream floating-point grouping for integer scheduling differences in long blocks.
  - **Priority, `eflags`, & aliased stack slots:** static priority sums shifted `branch_feeder`, `height`, `nsucc`, `critical_path`, `reads_memory` (`sflags & 1`), and FP `writes_memory`; `sched_dynamic_priority` adds U/V pairing boost (`sched_can_pair_uv`) for ready or latency-0 single-pred successors; ties break by pre-scheduling `node->index`. `sched_flags_def_unused` omits WAW `eflags` edges when unused; stack locals sharing a slot with an address-taken symbol (`flags5 & 2`) route through `g_sched_store_list`/`g_sched_load_list`.
  - **`volatile` barriers** (`c2/sched/sched_build_dependency_graph.c:70,102,132`): any operand with `flags & 0x40` (`volatile`) calls `sched_make_barrier(node)`, creating a hard scheduling barrier that prevents `/G5` `schedule_instructions` from hoisting `mov reg, [esp+...]` ahead of callee-saved `push`es.
  - **FPO prologue/epilogue scheduling release** (`c2/sched/sched_release_prologue_epilogue.c`, `sched_break_dep_by_displacement.c`, `sched_select_cycle.c:44-63`): for FPO functions (`fn->flags & 0x10`), C2 releases up to 10 callee-save `push`es into the entry block so `/G5` interleaves them with early body loads and dynamically adjusts `[esp+N]` displacements (`sched_adjust_memory_operand`) across `push`es; a `volatile` load barrier suppresses this.
- **Late register value CSE** (`c2/postopt/late_register_value_cse.c`):
  - In `server_map_extract.cpp` (SP4 `/O2 /G5 /GX`), initialize `found` before `types`, clear `counts` before `spawns`, then load the entity text. VC6 uses `ebp` for the first count and `esi` for the EH state. Swapping just the two flag initializers changes two bytes. With a plain `char*`, `while (1) { if (!text) break; ... }` keeps the cursor in `edi` across allocation and reset. Both `while (text)` and `for (;;) { if (!text) break; ... }` produce 1,014 bytes instead of 999.
  - Replaces constant/memory/symbol operands (skipping `volatile`, `flags & 0x40`) with the topmost matching register value class (LIFO `local_40`), explaining `esi` vs `ebx` selection for zero stores such as `__$EHRec$ = 0` in `ServerExtractMapNameAndIntermissionSpawn` (`0x10055b10`).
- **Multiply-by-constant `LEA` lowering & LICM aliasing** (`c2/emit/emit_mul_decomposition.c`, `c2/lower/expand_mul_by_constant.c`, `c2/globopt/mark_loop_invariants.c`):
  - `* 300` lowers as `*3 *5 *5 *4` via temp tuples inserted before `anchor`; `mark_loop_invariants` excludes `g_loop_killed_syms` expanded through `alias_class_members`.
- **x87** (`c2/x87/x87_fold_fxch_into_load_order.c`, `x87_block_fxch_scheduling.c`, `x87_arith_peephole.c`):
  - Inline `Min`/`Max` float comparison emits `fld 1.0f; fcomp st(1); fnstsw ax; test ah, 1; je` (verified in `mfOpen` `0x2007b0d0` Unreal 224v `ScaleByteBrighten` table initialization).
  - Double-precision vs float-precision literals and operand evaluation order directly control x87 stack order and spills.
  - **Projection temporaries** (SP4 `/O2 /G5 /GX /Ob2`): binding a dot product to `const float&` can change the `fld`/`fmul` operand order both for that expression and for a later projection in the loop. Compare an inline expression, a named `const float`, and a `const float&` separately. The reference reproduces both projections in `src/RendOGL/patch_planes.cpp` (`0x200345f0`).
  - **Explicit narrowing can affect x87 load order even at a float destination.** In `src/RendOGL/frustum.cpp` (`0x20048fd0`, SP4 `/O2 /G5 /GX /Ob2`), a `double` first product with implicit conversion of the sum to `float` gives `fld [ecx]; fmul [edx]`. Casting the sum explicitly to `float` reverses those operands without changing the store. In `src/RendOGL/math_util.cpp` (`0x20001a80`, `/O2 /G5`), promoting each product via one `double` operand and narrowing the sum puts the Z product before X, still using DWORD memory operands.

---

## Inlining, Intrinsics & C++ Idioms

- **Implicit assignment and inline depth** (SP4 `/O2 /G5`, `src/RendOGL/effector_copy.cpp`, `0x200362b0`). With `#pragma inline_depth(1)`, assigning the whole surface settings object inlines its compiler-generated assignment but leaves a call to the color member's by-value `operator=` with hidden result storage. The same depth lets forced-inline array helpers call out to `Realloc` and `InitializeSized`. Raising the depth to 2 grows the function from 861 to 1,019 bytes. At depth 1, reversing `capacity = count = n` alone changes six bytes; separate outer loop variables change 15 bytes starting at `+0x19`, with no size change in either case.

- **An inlined getter can change later reload order** (VC6 SP4 `/O2 /G5 /GX /Ob2`): In `src/RendOGL/poly_blend_prepare.cpp` (`0x20030380`), reading the vertex count through `BatchVertexCount()` and then reading the index count directly produces the same initial loads and stack stores as two direct reads. At both the loop entry (`+0xa7`) and the zero-iteration path (`+0x17e`), the getter version reloads indices into EAX before vertices into ECX. Two direct reads reverse those instructions while keeping the register assignments. Check COFF targets when diagnosing apparent stack swaps: reversing the initial reads also reverses their relocations, which a masked diff hides.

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
- **`double inv = 1.0f / length;` vs `float inv = 1.0f / length;` in vector normalization**: in VC6 SP4 `/O2 /G5`, declaring `double inv = 1.0f / length;` still emits `fld DWORD PTR 1.0f; fdiv [len]`, and can cause `v[i] *= inv;` to emit `fld [v0]; fmul st, st(1); fstp [v0]; ...; fstp st(0)` instead of `fld st(0); fmul [v0]; fstp [v0]; ...; fmul [v2]; fstp [v2]`.
- **Reusing the `max` local for RGB rescaling** (VC6 RTM `/O2 /G5 /Ob2`, `src/ShineMap_v50/lighting.cpp`, `BakeSurfaceVertexColors` at `0x0043b5b0`): writing `max = 255.0f / max; rgb[0] *= max; rgb[1] *= max; rgb[2] *= max;` drops a jump and switches `fld st(0); fmul [rgb]` to `fld [rgb]; fmul st, st(1)` compared with declaring a separate `float scale = 255.0f / max;` (18 differing bytes, same 276-byte size).
- **Struct-pointer helper vs `const float*` parameter for 3-float copies**: passing a `const float*` parameter (e.g. `Copy3(target, e->origin)`) forces `add reg, 0x1c` before indexed reads (`[reg]`, `[reg+4]`, `[reg+8]`), whereas passing the enclosing struct pointer (`CopyEnt(float* out, CEntity* e)`) reads `[reg+0x1c]`, `[reg+0x20]`, `[reg+0x24]` directly with zero `add` (verified in `UpdateBotMovementAndAimControls` `switch (mainObjective->moveTo)`).


---

## Exception Handling & CRT Initializers

- **`_setjmp` in a constructor** (SP4 `/O2 /G5 /GX`): VC6 recognizes `extern "C" int __cdecl _setjmp(int*)` and emits `__setjmp3` with the buffer, `3`, `___CxxLongjmpUnwind@4`, the current EH state and the function's `FuncInfo`. Both call sites in `src/RendOGL/png.cpp` (`0x2008a8d0`) reference the same `$T` record as the EH thunk. The function body thus has direct relocations to the EH data as well as to the handler.
- **Testing a pointer return** with the same flags in `png.cpp`: testing the result of the second `png_create_info_struct` call directly emits `test eax,eax`. Assigning it to a named pointer and testing that pointer emits `cmp eax,edi` with EDI already zero, even though the pointer has no later use.
- **Dual catch handlers** (`OGL_CATCH` in `include/ogl_runtime.h`, `src/ShineEng/guard.h`): VC6 emits two catch handlers (throw `char*` by value, then catch-all logging frame name and bare rethrow), a `.text$x` thunk jumping to `___CxxFrameHandler`, and a `FuncInfo` table (`magic = 0x19930520`).
- **`/GX` vs `/GX /EHc-` vs `/EHsc-`**: alters EH state transitions and register/stack spills substantially.
  - Exception specifications can affect **spill order across a later call**. In `src/RendOGL/effector_script.cpp` (`0x2003f230`, SP4 `/O2 /G5 /GX /Ob2 /EHsc-`), with `_stricmp` already declared `throw()`, adding `throw()` to `strtok` swaps the stack slots for the second token and the array index (`ebp-20h` and `ebp-24h`) and reverses the reloads after array reallocation. All four differing bytes disappear without changing the array code.
  - A per-function exception specification can also change the zero test after a call. With SP4 `/O2 /G5 /GX /Ob2 /EHsc-` in `src/RendOGL/procedure_parse.cpp` (`0x2000b750`), adding `throw()` to the imported `_stricmp` declaration replaces all seven `cmp eax,ebx` instructions (EBX holds zero) with `test eax,eax`. The rest of the function retains its layout. Removing `/EHsc-` globally also changes the prologue and other code.
  - Example: `/EHsc-` separates a TIFF raster spill from the saved `this` pointer in `image_formats.cpp`.
- **`.CRT$XCU` static initializers**: VC6 numbers `_$E` helpers locally; changing declarations can renumber them. Under `/Ob2`, construction and `atexit` registration are combined for early registries (`renderer_cvars.cpp`).

---

## Literals, COMDATs & Linker Layout

- **Empty COFF sections can raise group alignment.** With VC6 LINK 6.00.8447,
  `/merge:.CRT=.data /dll /noentry /nodefaultlib /opt:noref` and an 8-byte
  aligned first `.data` object, a test ending `.CRT$XIZ` at section offset
  `0x718` placed `.data` at `0x718`. Forcing `__allmul` and `__chkstk` from
  the VC98 SP6 `msvcrt.lib` moved it to `0x720`. Both helpers have empty
  `.data` sections with `IMAGE_SCN_ALIGN_16BYTES`. A separate MASM `PARA`
  contribution named `.data` had the same effect; naming it `.data$Z`
  left the initial `.data` group at `0x718`. Check the group name and
  alignment field even when `SizeOfRawData` is zero.
- **String literal emission order**: VC6 emits `.data` string literals in **post-`block_mover` final code order**, not lexical C++ source order — so `.data` order fingerprints the final basic-block layout.
- **Empty string COMDAT**: `""` (`??_C@_00A@?$AA@`) is emitted as a zero-initialized `.bss` COMDAT placed in the virtual tail of `.data` with no file bytes (`0x2021469c` in `RendOGL.dll`, verified in `OGLRenderer::LogWindowsPixelFormat` `0x2007a0f0`).
- **Padding / alignment**: pooled strings and static guard names are 4-byte aligned with zeros; `.text$x` handlers are 16-byte aligned with `INT3` (`0xCC`), stopping at the virtual end of `.text`.
- **Duplicate literals**: VC6 can pool or place identical strings at different VAs; `decomp/config/rendogl_literals.json` records per-site `overrides` where needed.
- **`wibo` PCH limit**: `wibo 1.3.0` can report spurious compiler errors even in eight-file `/Yu` batches, below the reported crash at 21 or more files (`decompals/wibo#186`). Identical inputs passed individually. `try_match.py` caps wibo `/Yu` batches at eight and retries each missing object once in a separate compiler process.
