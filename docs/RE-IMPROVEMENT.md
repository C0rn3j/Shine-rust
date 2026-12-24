# Reverse-engineering improvement checklist

Use this as the implementation backlog for `ShineEng.dll` and `RendOGL.dll`.
Checked items describe work already verified at the stated scope. Unchecked
items are proposals. When completing one, link the script, test, export or
worked example and update [AGENTS.md](../AGENTS.md) with the tested workflow.
The current agent instructions remain in force until edited.

See [Ghidra helper usage](../scripts/ghidra/README.md) for the implemented
commands. Focused Java entry points share implementations with combined reports.

## Suggested order

| Priority | Work | Speed benefit | Quality benefit |
|---|---|---|---|
| 1 | Audit function boundaries and missing entries | High | Very high |
| 2 | Recover C++ inheritance and typed vtables | Very high | Very high |
| 3 | Share batch analysis tools | Very high | High |
| 4 | Compare gameplay with the original at runtime | Medium | Very high |
| 5 | Automate annotation checks | High | High |
| 6 | Recover shared engine infrastructure | Very high | High |
| 7 | Export searchable analysis inventories | High | Medium |

**First milestone:** build the reusable MCP helper, run read-only boundary
and callback audits, and validate signatures, layouts and renames. Use the
[Sonic explosion](SONIC-EXPLOSION.md) as a regression case.

**Second milestone:** recover class relationships and vtables, type verified
slots and export the results. Start with server entities, then expand to both
DLLs. Commit between milestones.

## 1. Function boundaries and missing entries

- [x] Require inspection of entry bytes, references, surrounding instructions,
  expected end and resulting decompilation before accepting a new function.
- [x] Recover selected startup, network and renderer callbacks with the
  existing `scripts/Recover*.java` scripts. Several support preview and rollback.
- [x] Repair two false splits in ShineEng: `1005fa60` belongs to the rounding
  loop in `InitializeSonicSellProjectile` (`1005f970`); `1011db50` consumes
  flags from the preceding `DEC` in `ThinkWeaponSupersonic` (`1011daa0`).
  Define nine related static initializers and three factory exception handlers
  (inventory commit `8775d8a`).
- [x] [AuditFunctionBoundaries.java](../scripts/ghidra/AuditFunctionBoundaries.java)
  reports fallthrough, incoming flags, missing references, mixed and mismatched
  stack cleanup, executable gaps, raw callback candidates and references to
  non-entries. Full `audit` checks decompiler register and stack hints for
  every function. `quick` skips decompilation.
- [x] [Disposable boundary fixture](../scripts/test-boundary-audit.py) exercises
  a split between `DEC` and `JZ`, conflicting returns, unowned instructions
  and a raw table reference to an undefined function.
- [ ] Classify callback and unregistered function candidates by table type.
  Walk initializers, vtables, factory records, frame events, callback arrays
  and exception metadata. Check raw pointers as well as Ghidra references.
- [ ] Include the DLL, RVA, evidence, candidate extent and reason in each
  finding. Separate padding, embedded data, thunks, tail calls and unwind
  handlers from ordinary function candidates. Review ambiguous cases manually.
- [x] [Live Sonic regression](../scripts/test-ghidra-mcp.py) checks that the
  two false entries remain absent, all twelve recovered entries remain defined,
  and repeated exports agree without changing the program token.

## 2. C++ hierarchy and virtual dispatch

- [x] Recover `ShineClassHierarchyNode`, `ShineEntityFactory` and selected
  vtable layouts (including `ShineSystemVtable` and `CIdealWorldVtable`).
- [x] Identify the Sonic and VolumeBuhh vtable globals, shared projectile
  layout, typed receivers and key overrides. The table below uses byte offsets.

| Slot | Sonic projectile (`10157b1c`) | VolumeBuhh (`10157db0`) |
|---|---|---|
| `+0x80` | `InitializeSonicSellProjectile` | `SonicWaveSpawnOrPrepare` |
| `+0x84` | `DetonateExpiredBlasterOrSonicProjectile` | `VolumeBuhhAdvanceEffectStages` |
| `+0xa0` | `DetonateSonicProjectile` | `UpdateVolumeBuhhDamageAndTraces` |

- [x] [ExportAnalysis.java](../scripts/ghidra/ExportAnalysis.java) collects
  typed class and factory records, references and candidate vtable slots.
- [x] Export observed parent edges from the selected ShineEng constructor
  sequence via `ExportClassHierarchy.java` and verify the Sonic parent.
  Extended `ExportAnalysis.java` to decode all 100 `ShineClassHierarchyNode`
  registrations and all 106 `ShineEntityFactory` registrations (all 206
  typed in Ghidra and exported in `progress/ShineEng-classes.csv`).
- [x] Cross-check
  registration metadata, RTTI where available, constructor/destructor vtable
  writes, allocation sizes and class-size methods. Verified 0 RTTI records in
  either DLL, 96/99 matching factory `operator new()` vs vtable `+0x10`
  sizes (3 mismatches: `CS_Light_Object` `0x46c`/`0x468`,
  `CS_Trigger_Gravity_Object` `0x7ac`/`0x7a4`, `CS_ViewVoice_Object`
  `0x46c`/`0x468`), and resolved the single missing vtable stub (`10006a70`).
- [x] Map inherited slots, overrides, shared implementations and adjusting
  thunks. Named and typed all 159 `ShineEng.dll` `.rdata` vtables (160 tables,
  3,662 slots exported in `progress/ShineEng-vtables.csv`) and all 51
  `RendOGL.dll` `.rdata` vtables (52 tables, 763 slots exported in
  `progress/RendOGL-vtables.csv`), fixing the 7 prior `global-prefix` vtable
  warnings.
- [x] Define base and derived vtable structures with single-inheritance
  embedding in `/ghidra-mcp/`: 18 `ShineEng` vtable structs
  (`CShineObjectVtable` -> `CSObjectVtable` -> `CSMovedObjectVtable` ->
  `CSBaseSellObjectVtable`/`CSMissileObjectVtable`/`CSBuhhObjectVtable`/
  `CSBaseItemObjectVtable`/`CSBotObjectVtable`, `CSMovedGeomModelObjectVtable`
  -> `CSMGMDoorObjectVtable`/`CSMGMCranObjectVtable`, `CIdealExtendedDataVtable`,
  `CIdealObjectVtable` -> `CIdealInstructionObjectVtable`, `CUIControlVtable`
  -> `CUIScrollbarVtable`/`CUIWindowVtable`, `CIdealObjectCacheVtable`) and
  `RendOGL` (`OGLRendererVtable` expanded 70 -> 87 slots / 348B,
  `OGLRenderElementVtable` -> `OGLCurveRenderElementVtable`,
  `OGLModelBaseVtable` -> `OGLBspModelVtable`, `OGLTextureProcedureVtable` ->
  `OGLTextureProcedureExtVtable`).
- [x] Verify representative indirect calls in the decompiler after typing
  `ppVtable`/`vtable` on `CEntity`, `CIdealObject`, `OGLRenderElementBase`,
  `OGLModelBase`, and `OGLTextureProcedure` (e.g., `1005fb90`
  `entity->ppVtable->pfnOnSpawn(entity)`, `1004b3c0`
  `ent->ppVtable->pfnSlot68(ent, g_pPush_blocker)`, `1005c590`
  `this->ppVtable->base.pfnReadFields(this, archive, ...)`, `10070080`
  `ppVtable->pfnLinkToWorld(pCVar3)`, and `RendOGL 20013120`
  `DecompressBspVisibilitySet` recorded in
  `progress/verified-virtual-calls.csv`).
- [x] Replace `void *` slots in all core vtable structs with verified
  `__thiscall` / `__cdecl` `FunctionDefinition` pointers matching verified
  `RET n` cleanup bytes (zero size drift, zero stale refs): **247** slots in
  `ShineEng.dll` (17 entity/AI/UI vtable structs plus `CIdealObjectCacheVtable`,
  `CSystemInterfaceVtable` -> `CEngineRootVtable`, `CConsoleVtable`,
  `CSystemServiceVtable`, `CSoundBackend8Vtable` -> `CSoundBackend12Vtable`,
  `CDatagramDriverVtable`, `CWinsockLanDriverVtable`, and `CMemoryPoolVtable`,
  plus `CConsole::ppVtable` -> `CConsoleVtable *`) and **150** slots in
  `RendOGL.dll` (6 model/element/procedure structs plus all **87** slots of
  `OGLRendererVtable`). Fixed `EntityDispatchCollisionTouchCallbacks`
  (`1004ac00`) via `set_call_site_prototype` and annotated the 3
  class-size mismatches on `1015ca3c`, `1015cb80`, and `1015cc58`. All 8 prior
  `Type propagation algorithm not settling` warnings in `ShineEng` are resolved;
  remaining derived-slot wrap warnings in `CS_MGM_*` callers reflect base
  `CEntity::ppVtable` indexing past `sizeof(CSObjectVtable)`.
- [x] Resolved all **136** virtual-method `stack-cleanup` ABI mismatches
  (**99** across 89 functions in `ShineEng.dll`, including 40
  `Print*HierarchyTree*` and 15 `DeletingDestruct*`, and **37** across 22
  functions in `RendOGL.dll`, fixing `HandleHelpCommandLineArg`,
  `UpdateTextureHandlePixelsVirtual`, `UpdateTextureRecordPixelsVirtual`,
  `QueueFaceRenderElement*`, `QueueEffectQuad`, `RenderWorldFrame`, etc.)
  with **0** remaining virtual-method `stack-cleanup` findings in either
  DLL. Bound concrete class `this` namespaces (`44` `ShineEng` + `6`
  `RendOGL` functions), upgraded `+0x0` vtable pointer types on **25**
  existing class structs (`21` `ShineEng`, `4` `RendOGL`, including
  `CIdealEvent.ppVtable` -> `CIdealObjectVtable *`), and created
  inheritance-embedded `/ghidra-mcp/CSViewVoiceObject` (`1132B`) and
  `/ghidra-mcp/CSTriggerPushObject` (`1988B`). Updated
  [annotation_quality.py](../scripts/annotation_quality.py) (with regression
  test in [test-annotation-quality.py](../scripts/test-annotation-quality.py))
  so pure class-namespace qualification (`Foo` -> `Class::Foo`) does not
  falsely flag `Foo` as stale.
- [x] **Hard DB issues (Milestone 7):**
  - Dropped `ShineEng.dll` `high`-priority functions from **34 -> 0** (**0**
    in both DLLs): typed the 5 `ShineScheduledNetworkCallback` globals
    (`0x10168720..0x10168780`), created `/ghidra-mcp/BuiltInAIProcedureEntry`
    (`12B`), typed `g_aBuiltInAIProcedureTable[153]` at `0x1017d280`, and
    added `145` missing `DATA` cross-references (`5` net + `140` AI) covering
    all **34/34** `high`-priority callbacks (`152` AI procedure entries total).
  - Unlocked `"Unknown calling convention -- yet parameter storage is locked"`
    warnings: fixed all **49/49** in `RendOGL.dll` and **445** verified
    standard-ABI functions in `ShineEng.dll` (**396** `__cdecl`, **27** 0-arg
    vtable `__cdecl`, **8** `__stdcall`, **11** `__thiscall`, plus **3**
    bonus `__cdecl` commands), resolving **450** `ShineEng` and **51**
    `RendOGL` review findings with **0** `stale`, **0** `layout`, and **0**
    new `stack-cleanup` regressions.
  - Cleared the `char ********` `Type propagation algorithm not settling`
    cycle in `RendOGL 2003ced0` (`EffectorCompileLayer`) by typing `local_80`
    as `char *` (`28 -> 0` runaway pointer casts).
  - Root-caused the remaining `14` `ShineEng` `CWaypointNode` /
    `CNavPathState` `Type propagation` warnings (interior `aDescriptors`
    indexing + `float` vs `float[3]` stack-output pointers passed to
    `GetTargetDescriptorPosition`), verified `CUserCmd::aAngles` `array-access`
    (`8` sites) is intentional 4-byte struct zeroing, and left
    `OGLRenderStateFlags` untouched (no in-place enum edit tool in MCP).

## 3. Shared batch tools

- [x] [MCP export](../scripts/export_progress_mcp.py) checks executable paths
  and recorded SHA-256 values for both programs. The
  [refresh script](../scripts/update_progress.sh) also supports offline export.
- [x] Exercise bulk decompilation, transactional edits and adjusted pointers
  during Sonic analysis. The temporary investigation helpers were local.
- [x] Extract the shared HTTP client into [ghidra_mcp.py](../scripts/ghidra_mcp.py). Reuse it
  from the exporter. Require explicit program paths, verify the on-disk hash
  against Ghidra and the selected baseline, and cache verification per session
  and program identity. Revalidate on reconnect, reopen or file change.
- [x] Support bulk decompilation, compact summaries, diffs, layout assertions,
  local preview and atomic prototype plus variable edits for one function.
- [x] Verify persistence and rollback on a disposable project with
  [test-ghidra-edits.py](../scripts/test-ghidra-edits.py).
- [x] Add tests for a wrong DLL, unavailable scripting, stale change tokens,
  partial failures, idempotent reruns and preservation of user-defined data.
  Keep the existing GUI/offline workflow available.

## 4. Runtime comparisons

- [x] Establish deterministic AI comparison with
  [compare-ai.py](../scripts/compare-ai.py) and the
  [AI debugging guide](AI-DEBUGGING.md). Renderer parity tests also exist
  in [test-gl-parity.py](../scripts/test-gl-parity.py).
- [ ] Extend the staged original-versus-native runner to weapons, physics
  and client effects. Record DLL and asset identity, map, rules, inputs,
  seed, frame delta, clock and tolerance for every fixture.
- [ ] For Sonic, capture spawn and think times, stage transitions, all 26
  probes, effective radius and damage, target damage and velocities before
  and after each stage, and client wave positions and bounces.
- [ ] Cover open space, enclosed rooms, sky, occlusion, direct hits, grounded
  and airborne targets, cloud center and edge, and multiple frame deltas.
  Compare the DLL defaults with both DM rules profiles.
- [ ] Test the static predictions: integer preparation delay, rounded
  horizontal amplitude and gamma, quake based on effective damage, and cloud
  damage increasing with distance inside the radius. Preserve original traces
  as regression fixtures and report the first divergent tick.

## 5. Annotation quality and rename consistency

- [x] Keep Ghidra authoritative and track implementation, deployment and
  verification separately in the [progress manifests](../progress/README.md).
- [x] Reject `-BAD-` and deleted structure references during progress refresh.
- [x] Apply adjusted pointers to Sonic trace and reflection cursors. For
  example, `10060e30` now shows `ADJ(directionZ)->flEnergy` for the store
  formerly displayed as `pfVar4[-5]`.
- [x] [ValidateAnnotations.java](../scripts/ghidra/ValidateAnnotations.java)
  flags undefined returns, generic parameters, untyped `this`, mismatched
  `RET n` and broken fields. `decompile --compare` reports new warnings
  and `unaff_*`, `in_stack_*` and `extraout_*` hints for selected functions.
- [x] Check explicit comment claims about calling convention, argument count
  and return values. Compare decompiler warnings against the committed baseline.
- [x] Classify compiler helper candidates and distinguish documented slot
  reuse from high symbols sharing stack storage. Preserve the underlying
  findings for review in [RE tracking](../progress/README.md#function-review-and-re-milestones).
- [x] Add structure checks for size and offset drift, constant-offset access candidates,
  frequently used placeholder fields, array strides and interior pointers.
- [x] Generate a downstream review list on refresh after edits: embedded
  layouts, pointer fields, globals, affected prototypes, adjusted-pointer
  users and known caller sites. Inspect unresolved indirect calls manually.
- [x] `validate` checks undefined globals, raw cvar pointers, shadowed labels
  and float prefixes. `audit` reports undefined callback candidates.
- [x] Extend prefix checks to integer, floating-point, pointer, string, array
  and structure conventions and inspect initialized callback targets.
- [x] Add [AuditStaleReferences.java](../scripts/ghidra/AuditStaleReferences.java) plus a repository search for old names.
  Check symbols, comments, field descriptions, bookmarks, manifests, Rust,
  scripts and documentation. Review historical quotations and shared names
  by address before replacing them.
- [x] Combine validation, access evidence and automatic rename checks in
  [annotation review](../progress/README.md#annotation-review). Separate new
  regressions from the existing backlog and preserve reviewable evidence.
- [x] Track independent RE milestones per function: identified, boundary
  verified, ABI verified, parameters typed, return verified, locals annotated,
  behavior understood and runtime verified. A name alone satisfies only the
  first milestone. Keep these out of implementation completion statistics.

## 6. Shared infrastructure recovery order

These are subsystem-wide reviews. Existing partial layouts and annotations
are starting points. For each pass, check a representative set of callers,
update shared types, validate downstream decompilation and export the results.

- [ ] Entity hierarchy, virtual methods and overrides.
- [ ] Registration, factory tables and numeric class IDs.
- [ ] Collision traces, masks, surfaces and result structures.
- [ ] Movement modes, entity physics and time integration.
- [ ] Damage, knockback, hit locations and means of death.
- [ ] Network event packing and client dispatch.
- [ ] Console variable registration, parsing and numeric caches.
- [ ] Client effect allocation, update, rendering and retirement.
- [ ] Animation descriptors, frame events and completion callbacks.
- [ ] Renderer interfaces, vertex formats and submission paths.

## 7. Searchable inventories and concurrent work

- [x] Export functions, structures, enums and globals for both DLLs using
  [ExportProgressInventory.java](../scripts/ExportProgressInventory.java).
- [x] `inventory` exports direct and indirect calls, code pointers, typedefs,
  class records and candidate vtable slots to local JSON for either DLL.
- [x] Generate [per-DLL inventories](../progress/README.md#analysis-inventories): `-vtables.csv`,
  `-classes.csv`, `-callbacks.csv`, `-typedefs.csv`, `-function-quality.csv`
  and `-callgraph.json` under `progress/`. Distinguish direct calls, verified
  virtual targets and unresolved indirect calls.
- [ ] Add a gitignored `.cache/ghidra/<program>/<address>.c` for fast
  searches across decompiled functions. Key it by binary identity and the
  complete Ghidra change token. Invalidate stale results after edits or
  reopening. Keep decompiled source out of Git.
- [ ] Add a scoped export-diff helper that selects addresses, types and enums
  by stable key. Preview dependent rows, preserve unrelated work and detect
  concurrent changes before staging. Test with two investigations touching
  the same CSV.

## 8. AGENTS.md changes to make as tooling lands

- [x] Document commands, prerequisites, preview/apply behavior, evidence
  requirements, rollback, save and verification for each tested tool.
- [x] Document adjusted pointers: use the cursor's byte displacement from
  the containing object, verify the stride, then check `ADJ()` field accesses.
  Include the Sonic example above.
- [ ] Document session-level identity checks, cache invalidation, scoped
  commits, rename checks and the distinction between static and runtime evidence.
- [ ] Review the current **always build** instruction with the project owner.
  If approved, replace it with a change-specific validation matrix:

| Change | Proposed minimum validation |
|---|---|
| Ghidra annotations | Re-decompile, refresh inventories, audit signatures and layouts |
| Documentation | Check links, symbol names and addresses |
| Progress tools | Run exporter and progress-report tests |
| Portable gameplay | Native build and relevant tests or replay fixtures |
| Windows bridge | Matching Windows build and staged runtime tests |
| Shared ABI structures | All affected builds plus layout and calling-convention checks |
