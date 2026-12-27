# Reverse-Engineering Status & Backlog

Current state and remaining work for the `ShineEng.dll` and `RendOGL.dll` Ghidra
databases. Keep this document strictly describing what is true **now** and what
remains open — do not accumulate chronological changelogs.

- **Baselines (SHA-256):**
  - `ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
  - `RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`
- **References:** [AGENTS.md](../AGENTS.md),
  [progress/README.md](../progress/README.md),
  [scripts/ghidra/README.md](../scripts/ghidra/README.md),
  [SONIC-EXPLOSION.md](SONIC-EXPLOSION.md),
  [AI-DEBUGGING.md](AI-DEBUGGING.md)

## Current Database Snapshot

Metrics from the committed exports under [progress/](../progress/README.md):

| Metric | `ShineEng.dll` | `RendOGL.dll` |
|---|---:|---:|
| Functions | 6,903 | 2,310 |
| Structs (`/ghidra-mcp/` vtable structs) | 388 (53) | 282 (18) |
| Enums | 84 | 60 |
| Exported vtables (slots) | 160 (3,662) | 52 (763) |
| Class / factory records (`ShineEng-classes.csv`) | 206 (100 nodes, 106 factories) | 0 (no RTTI in either DLL) |
| RE priority `high` | **0** | **0** |
| RE priority `review` | 1,780 | 524 |
| Virtual-method `stack-cleanup` mismatches | **0** | **0** |
| Non-virtual `stack-cleanup` mismatches | **0** | **0** |
| Locked `unknown`-CC functions (real / import thunks) | **0** / 28 | **0** / 35 |
| `structure-access` | 112 | 47 |
| `placeholder-field` | **0** | **0** |
| `pointer-stride` | **0** | **0** |
| `untyped-this` | 318 | 22 |
| `undefined-return` (non-EH remaining) | 1,130 (**0**) | 593 (**0**) |
| `generic-parameter` | 350 | 200 |
| Unnamed `FUN_*` / `thunk_FUN_*` | **0** | **0** |
| `pointer-cvar` / `undefined-global` | **0** / **0** | **0** / **0** |
| `missing-callback` | **0** | **0** |
| `shadowed-global` / `global-prefix` | **0** / **0** | **0** / **0** |
| `fallthrough` / `comment-*` errors | **0** | **0** |

> Outside `generic-parameter`, `untyped-this`, and EH/stub `undefined-return`
> (`0` non-EH remaining in both DLLs), all `validate` checks are **0 / 0** in
> both DLLs.

## Current Tooling & Database State

### Tooling & Validation
- **MCP & export pipeline:** [ghidra_mcp.py](../scripts/ghidra_mcp.py) enforces
  explicit program paths, SHA-256 verification, and change-token checks;
  `create-struct` wraps `create_struct`, `move_data_type_to_category` (#721),
  and exact-size layout checks.
  [export_progress_mcp.py](../scripts/export_progress_mcp.py) and
  [update_progress.sh](../scripts/update_progress.sh) refresh CSV/JSON
  inventories and reject `-BAD-` or deleted structure references.
- **Boundary & annotation checks:**
  [AuditFunctionBoundaries.java](../scripts/ghidra/AuditFunctionBoundaries.java)
  (ignoring `INT3`/`NOP` padding),
  [ValidateAnnotations.java](../scripts/ghidra/ValidateAnnotations.java),
  [AuditStaleReferences.java](../scripts/ghidra/AuditStaleReferences.java), and
  [annotation_quality.py](../scripts/annotation_quality.py) (which treats pure
  `Foo` -> `Class::Foo` qualification as non-stale).
- **Decompile cache:**
  [ExportDecompileCache.java](../scripts/ghidra/ExportDecompileCache.java) and
  `ghidra_mcp.py export-cache` / `check-cache` maintain the gitignored
  `.cache/ghidra/{ShineEng,RendOGL}/<va>.c` cache keyed by `sha256` and
  `change_token`. Pass `SHINE_UPDATE_DECOMPILE_CACHE=1` to `update_progress.sh`
  to refresh stale caches.
- **Inventories & regression tests:** Per-DLL `-vtables.csv`, `-classes.csv`,
  `-callbacks.csv`, `-typedefs.csv`, `-function-quality.csv`, and
  `-callgraph.json` under `progress/`. Suites:
  [test-boundary-audit.py](../scripts/test-boundary-audit.py),
  [test-analysis-report.py](../scripts/test-analysis-report.py),
  [test-annotation-quality.py](../scripts/test-annotation-quality.py),
  [test-re-tracking.py](../scripts/test-re-tracking.py),
  [test-progress-report.py](../scripts/test-progress-report.py),
  [test-ghidra-mcp.py](../scripts/test-ghidra-mcp.py), and
  [test-ghidra-edits.py](../scripts/test-ghidra-edits.py).

### Database Coverage
- **Class metadata:** All 100 `ShineClassHierarchyNode` and 106
  `ShineEntityFactory` records are typed in Ghidra and exported in
  `progress/ShineEng-classes.csv` via
  [ExportAnalysis.java](../scripts/ghidra/ExportAnalysis.java).
- **Vtables & inheritance:** All `.rdata` vtables are named and typed (`52`
  `/ghidra-mcp/` vtable structs in `ShineEng.dll`, `18` in `RendOGL.dll`;
  `g_apReturnVoidStub1003c130Vtable` remains a mixed stub region). Core
  base/derived classes and vtable structs use single-inheritance embedding under
  `/ghidra-mcp/`.
- **Functions & ABI:** All non-EH functions are named (`0` `FUN_*`) with `0`
  `stack-cleanup`, `0` `placeholder-field`, `0` `pointer-stride`, `0`
  `high`-priority items, and `0` real non-EH `unknown`-CC functions (only DLL
  import thunks and MSVC EH stubs remain `unknown`).
- **Merged boundary regression checks:** [test-ghidra-mcp.py](../scripts/test-ghidra-mcp.py)
  verifies that `1005fa60` remains inside `1005f970` and `1011db50` remains
  inside `1011daa0`.

## Known Non-Issues & Ghidra MCP Guardrails

Do not spend turns trying to "fix" these:

- **`CUserCmd::aAngles` (`9` `array-access` in `ShineEng`):** Intentional 4-byte
  `MOV dword ptr` zeroing/copying of the 16-byte struct; leave `CUserCmd` alone.
- **`OGLRenderStateFlags` (`39` duplicate-value warnings in `RendOGL`):**
  `OGL_STATE_BLEND_KEEP` and `OGL_STATE_BLEND_MASK` both equal `0xFF`. MCP has
  no in-place enum edit tool, and deleting/recreating a referenced enum risks
  `-BAD-` references; leave untouched.
- **`Type propagation algorithm not settling` (`14` `ShineEng`, `2` `RendOGL`):**
  `ShineEng` hits stem from `CWaypointNode`/`CNavPathState` interior
  `aDescriptors` indexing and `float` vs `float[3]` stack-output pointers.
  `RendOGL` hits are `20082600` and bison's generated `YYSTYPE[200]` stack
  parser `ParseNvRegisterCombinerScript` (`2004f330`). Do not `recreate_struct`.
- **Original-engine class-size mismatches (`3`):** `CS_Light_Object`
  (`0x46c`/`0x468`), `CS_Trigger_Gravity_Object` (`0x7ac`/`0x7a4`), and
  `CS_ViewVoice_Object` (`0x46c`/`0x468`), annotated on `1015ca3c`, `1015cb80`,
  and `1015cc58`.
- **Valid array-cursor / union / base-embedding `structure-access` floor:**
  - `RendOGL` (`47`): `OGLEffectorLayer` (`19` in `200371c0` indexing
    `layers[1]`), `OGLRenderElementVtable` (`13` in `200233a0`) &
    `OGLModelBaseVtable` (`2` in `20013120`/`20013190`) calling derived slots
    through embedded base `pVtable`, `OGLModelBase` (`7` via shared
    `g_pCurrent_ogl_model`), `OGLStride12Grid` (`1` in `2006d6f0`, MSVC
    `delete[]` cookie at `ptr - 4`), and table/sort sweeps
    (`OGLScriptKeyword` `2`, `OGLSmdActionFrameEvent` `1`,
    `OGLRenderKeyPointerPair` `1`, `OGLNamedColor` `1`).
  - `ShineEng` (`112`): `ClientInputButton` (`26`, `CClientInput::aButtons[16]`),
    `ShineCollisionPlane` (`16`, 12 synthetic box planes),
    `CPushedEntityState` (`14`, rollback stack cursor `pCVar5[-1]`),
    `CSmdActionSlot` (`10`, `aSlots[8]`), `CWaypointTargetDescriptor` (`7`,
    negative-offset links), `ShineIntrusiveLink` (`4`, dual-bucket cursor
    `aNameBuckets[i] - 0x800 == aIdBuckets[i]` in `10149c30`/`10149c60`),
    table-end sentinel/stride sweeps
    (`BuiltInAIProcedureEntry` `6`, `CItemDef` `5`, `ClientMediaVariant` `4`,
    `CClientEngineState` `2`, `EntityFieldDescriptor` `1`), and derived
    `CEntity` (`16`, incl. `4` `nEntity_type == 0x29` -> `CSBotObject::nBot_slot_index` `+0x4f0` in `0x100c6620`/`0x100c7ed0`)/`CIdealObject` (`1`) accesses where high P-code reuses or
    propagates base return types.
- **Required MCP rules:**
  1. Verify baselines with `ghidra_mcp.Session.verify()` before editing.
  2. Call `move_data_type_to_category(..., "/ghidra-mcp")` immediately after
     `create_struct` or `create_function_signature`.
  3. Omit `new_name` in `modify_struct_field` unless intentionally renaming.
  4. Never call `recreate_struct` on referenced structs.
  5. Before calling `set_function_this_type` with a base struct, verify the
     function does not access fields past `sizeof(base)` (MCP cannot revert a
     function to `globalNamespace`).
  6. Always call `save_all_programs` before running
     `review=$(mktemp -d) && PROGRESS_JSON_DIR="$review" bash scripts/update_progress.sh`,
     and require `stale == 0`, `structure-size == 0`, and `0` new
     `stack-cleanup` / `comment-*` regressions before committing.

## Open Backlog

### 1. Remaining Ghidra Type & Signature Coverage
- [ ] Clear remaining `untyped-this` (`318` `ShineEng`, `22` `RendOGL`) and
  `generic-parameter` (`350` `ShineEng`, `200` `RendOGL`) findings in batches.
- [ ] Define structs for remaining `ShineClassHierarchyNode` classes that
  currently lack custom vtables or verified factory `operator new` sizes.
- [ ] Remaining non-vtable raw `+0x0` placeholders (`EngineInlineModel` has `0`
  xrefs in `ShineEng`; `UIElementGeometry::vtable` is the start of a 30-slot
  child-object array inside `UIWindow` stepped by `0xc` in `1003b220`).
- [x] All non-EH `undefined-return` findings are **0 / 0** in both DLLs
  (`ShineEng`: 43 handlers/comparators/helpers cleared; `RendOGL`: 458
  `LogGl*`/`LogWgl*` wrappers typed against Khronos headers with `RET 0xN`
  verification, incl. 4 documented HTT wrapper-signature quirks and 43
  sub-DWORD/`double` x86 stack-slot fixes).

### 2. Subsystem-Wide Semantic Recovery
- [ ] Entity hierarchy, virtual methods and overrides (remaining subclasses).
- [ ] Collision traces, masks, surfaces and result structures.
- [ ] Movement modes, entity physics and time integration.
- [ ] Damage, knockback, hit locations and means of death.
- [ ] Network event packing and client dispatch.
- [ ] Console variable registration, parsing and numeric caches.
- [ ] Client effect allocation, update, rendering and retirement.
- [ ] Animation descriptors, frame events and completion callbacks.
- [ ] Renderer interfaces, vertex formats and submission paths.

### 3. Runtime Parity, Tooling & `AGENTS.md`
- [ ] Extend the staged original-versus-native runner (beyond
  [compare-ai.py](../scripts/compare-ai.py),
  [compare-projectiles.py](../scripts/compare-projectiles.py),
  [compare-physics.py](../scripts/compare-physics.py), and
  [test-gl-parity.py](../scripts/test-gl-parity.py)) to client effects and
  remaining weapons, recording DLL/asset identity, map, rules, inputs, seed,
  frame delta, clock and tolerance.
- [ ] Capture Sonic runtime fixtures (spawn/think times, stage transitions, 26
  probes, effective radius/damage, velocities, client wave bounces) across open
  space, enclosed rooms, sky, occlusion, direct hits, grounded/airborne targets,
  cloud center/edge, multiple frame deltas and both DM rules profiles. (Static
  reference rechecks currently pass `sonic.txt` 9/9 and `churn.txt` 21/21;
  `bot-sonic.txt` matches projectile flight with bot-target movement diverging
  at tick 9/21/40.)
- [ ] Verify static Sonic predictions: integer preparation delay, rounded
  horizontal amplitude and gamma, quake from effective damage, and cloud damage
  increasing with distance inside the radius.
- [x] Add a scoped export-diff helper ([scoped_export_diff.py](../scripts/scoped_export_diff.py),
  [test-scoped-export-diff.py](../scripts/test-scoped-export-diff.py)) that
  selects addresses, types and enums by stable key, previews dependent rows,
  preserves unrelated work and detects concurrent changes before staging.
- [x] Document session identity checks, cache invalidation, scoped commits,
  rename checks and static-vs-runtime evidence in [AGENTS.md](../AGENTS.md), and
  replace the blanket **always build** rule with a change-specific validation
  matrix.
