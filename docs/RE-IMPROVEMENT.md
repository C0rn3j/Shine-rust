# Reverse-Engineering Status & Backlog

Current state and remaining work for the `ShineEng.dll` and `RendOGL.dll` Ghidra
databases. Keep this document describing what is true **now** rather than a
chronological log.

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
| Functions | 6,470 | 1,813 |
| Structs (`/ghidra-mcp/` vtable structs) | 296 (29) | 257 (8) |
| Structs (`/ghidra-mcp/` vtable structs) | 297 (29) | 257 (8) |
| Enums | 74 | 56 |
| Exported vtables (slots) | 160 (3,662) | 52 (763) |
| Class / factory records (`ShineEng-classes.csv`) | 206 (100 nodes, 106 factories) | 0 (no RTTI in either DLL) |
| RE priority `high` | **0** | **0** |
| RE priority `review` | 2,645 | 772 |
| RE priority `review` | 2,632 | 742 |
| Virtual-method `stack-cleanup` mismatches | **0** | **0** |
| Non-virtual `stack-cleanup` mismatches | 17 | **0** |
| Non-virtual `stack-cleanup` mismatches | 1 | **0** |
| Locked `unknown`-CC functions | 117 | **0** |
| `structure-access` | 506 | 113 |
| `untyped-this` | 990 | 232 |
| `undefined-return` | 1,345 | 758 |
| `generic-parameter` | 1,171 | 464 |
| `pointer-cvar` / `undefined-global` | 81 / 7 | 17 / **0** |
| `missing-callback` | 362 | 21 |
| `shadowed-global` / `global-prefix` | 2 / 5 | 3 / 2 |
| `fallthrough` / `comment-*` errors | **0** | **0** |

## Current Completed State

### Tooling & Validation
- **MCP & export pipeline:** [ghidra_mcp.py](../scripts/ghidra_mcp.py) enforces
  explicit program paths, on-disk/Ghidra SHA-256 verification, and change-token
  checks. [export_progress_mcp.py](../scripts/export_progress_mcp.py) and
  [update_progress.sh](../scripts/update_progress.sh) refresh all CSV/JSON
  inventories and reject `-BAD-` or deleted structure references.
- **Boundary & annotation checks:**
  [AuditFunctionBoundaries.java](../scripts/ghidra/AuditFunctionBoundaries.java)
  (ignoring `INT3` and `NOP` alignment padding),
  [ValidateAnnotations.java](../scripts/ghidra/ValidateAnnotations.java),
  [AuditStaleReferences.java](../scripts/ghidra/AuditStaleReferences.java), and
  [annotation_quality.py](../scripts/annotation_quality.py) (which does not flag
  pure `Foo` -> `Class::Foo` namespace qualification as stale).
- **Inventories & tests:** Per-DLL `-vtables.csv`, `-classes.csv`,
  `-callbacks.csv`, `-typedefs.csv`, `-function-quality.csv`, and
  `-callgraph.json` under `progress/`. Regression suites:
  [test-boundary-audit.py](../scripts/test-boundary-audit.py),
  [test-analysis-report.py](../scripts/test-analysis-report.py),
  [test-annotation-quality.py](../scripts/test-annotation-quality.py),
  [test-re-tracking.py](../scripts/test-re-tracking.py),
  [test-progress-report.py](../scripts/test-progress-report.py),
  [test-ghidra-mcp.py](../scripts/test-ghidra-mcp.py), and
  [test-ghidra-edits.py](../scripts/test-ghidra-edits.py).
- **Decompile cache & struct helper:**
  [ExportDecompileCache.java](../scripts/ghidra/ExportDecompileCache.java) and
  `ghidra_mcp.py export-cache` / `check-cache` maintain the gitignored
  `.cache/ghidra/{ShineEng,RendOGL}/<va>.c` cache with `manifest.json` keyed by
  `sha256` and `change_token` (opt-in refresh via
  `SHINE_UPDATE_DECOMPILE_CACHE=1` in `update_progress.sh`). `ghidra_mcp.py
  create-struct` wraps `create_struct`, `move_data_type_to_category` (#721),
  and exact-size layout assertion.

### Hierarchy, Vtables & ABIs
- **Runtime class metadata:** All 100 `ShineClassHierarchyNode` and 106
  `ShineEntityFactory` registrations are typed in Ghidra and exported in
  `progress/ShineEng-classes.csv` via
  [ExportAnalysis.java](../scripts/ghidra/ExportAnalysis.java).
- **Vtables & typed virtual slots:** All 159 `ShineEng.dll` `.rdata` vtables
  (160 tables total) and all 51 `RendOGL.dll` `.rdata` vtables (52 tables total)
  are named and typed. **397** virtual method slots across **33** core vtable
  structs use verified `__thiscall`/`__cdecl` `FunctionDefinition` pointers
  (`247` in `ShineEng.dll`, `150` in `RendOGL.dll` including all 87 slots of
  `OGLRendererVtable`).
- **Inheritance & struct vtable pointers:** Core base/derived vtable structs use
  single-inheritance embedding under `/ghidra-mcp/`, and `+0x0` vtable pointers
  are typed on core/existing class structs (including `CEntity`, `CIdealObject`,
  `CIdealEvent`, `CConsole`, `UIWindow`, `CRealShineApp`, sound/network/cache
  structs, `OGLRenderElementBase`, `OGLModelBase`, `OGLTextureProcedure`,
  `OGLEffector`, `OGLLightFlareInstance`, `OGLParticleSpray`, and
  `OGLStripMesh`). Inheritance-embedded `/ghidra-mcp/CSViewVoiceObject` (1132B),
  `/ghidra-mcp/CSTriggerPushObject` (1988B, `flGamma` typed as `float`), and
  `/ghidra-mcp/CSJumpPadTriggerObject` (1980B), and
  `/ghidra-mcp/CSAirCarBirthObject` (1256B) are defined.
  `FindOrCreateModelByName` (`RendOGL 2000e9c0`) types `local_18` as
  `OGLBspModel *` (clearing 210 `OGLModelBase` `structure-access` findings),
  and 9 tag-verified (`dwType_and_flags & 0x3c == 0x14`) `AICallback_C_*`
  callbacks are typed with `CIdealCircumstance *`. All 32
  `*_GetTargetsFild` callbacks are typed with `CIdealObjective *`,
  `FindOrCreateIdealObjectType5` (`100ee210`) and
  `BuildIdealOperationType5Chain` (`100ee4a0`, `__thiscall`) return
  `CIdealCircumstance *`, `AIFindOrCreateObjective` (`100d2410`) returns
  `CIdealObjective *`, and `CIdealObject::pChain_next` is typed at `+0x44`.
  All 53 `AICallback_*_Check` callbacks and `CIdealObjective`'s
  `pParent_obj`/`pSibling_obj`/`pChild_obj` fields are typed as
  `CIdealObjective *`, and the 4 projectile deviation evaluators
  (`100a6cc0`, `100a7500`, `100a9590`, `100aa230`, `100a8160`) type `proj_list`
  as `CIdealCircumstance *`, and 4 `AICallback_*_Think` callbacks
  (`100954e0`, `10095950`, `1009dfb0`, `1009e4b0`) take `CIdealObjective *`.
  `RendOGL` `ResolveBspSurfaceMaterials` (`20012600`) is typed on
  `OGLBspModel *`.
- **Zero virtual `stack-cleanup` & zero `high`-priority functions:** Every
  virtual-method `stack-cleanup` mismatch in both DLLs is resolved (`0`
  remaining). All 5 `ShineScheduledNetworkCallback` globals
  (`0x10168720..0x10168780`) and `g_aBuiltInAIProcedureTable[153]`
  (`0x1017d280`, `/ghidra-mcp/BuiltInAIProcedureEntry`, 12B) are typed with
  `DATA` cross-references, leaving `0` `high`-priority functions in both DLLs.
- **Locked `unknown`-CC cleanup:** `0` remain in `RendOGL.dll` (all 49 fixed)
  and `117` remain in `ShineEng.dll` (non-ECX register inputs, tail jumps, mixed
  returns, or ambiguous cases). `RendOGL 2003ced0` (`EffectorCompileLayer`) no
  longer hits `Type propagation algorithm not settling`.
- **Section 1 reference note:** False splits at `1005fa60` (inside
  `CSBlasterSellObject::InitializeSonicSellProjectile`, `1005f970`) and
  `1011db50` (inside `ThinkWeaponSupersonic`, `1011daa0`) remain merged and are
  checked by [test-ghidra-mcp.py](../scripts/test-ghidra-mcp.py).

## Known Non-Issues & Ghidra MCP Guardrails

Do not spend turns trying to "fix" these:

- **`CUserCmd::aAngles` (`8` `array-access` in `ShineEng`):** Intentional 4-byte
  `MOV dword ptr` zeroing/copying of the 16-byte struct; leave `CUserCmd` alone.
- **`OGLRenderStateFlags` (`39` duplicate-value warnings in `RendOGL`):**
  `OGL_STATE_BLEND_KEEP` and `OGL_STATE_BLEND_MASK` both equal `0xFF`. MCP has
  no in-place enum edit tool, and deleting/recreating a referenced enum risks
  `-BAD-` references; leave untouched.
- **Remaining `Type propagation algorithm not settling` (`14` `ShineEng`
  `CWaypointNode`/`CNavPathState`, `1` `RendOGL` `20082600`):** Driven by
  interior `aDescriptors` indexing and `float` vs `float[3]` stack-output
  pointers passed to `GetTargetDescriptorPosition`. Do not `recreate_struct`.
- **Original-engine class-size mismatches (`3`):** `CS_Light_Object`
  (`0x46c`/`0x468`), `CS_Trigger_Gravity_Object` (`0x7ac`/`0x7a4`), and
  `CS_ViewVoice_Object` (`0x46c`/`0x468`), already annotated on `1015ca3c`,
  `1015cb80`, and `1015cc58`.
- **Required MCP rules:**
  1. Verify baselines with `ghidra_mcp.Session.verify()` before editing.
  2. Call `move_data_type_to_category(..., "/ghidra-mcp")` immediately after
     `create_struct` or `create_function_signature`.
  3. Omit `new_name` in `modify_struct_field` unless intentionally renaming.
  4. Never call `recreate_struct` on referenced structs.
  5. Before calling `set_function_this_type` with a base struct, verify the
     function does not access fields past `sizeof(base)` (otherwise
     `structure-access` regressions appear and MCP cannot revert the function to
     `globalNamespace`).
  6. Always call `save_all_programs` before running
     `review=$(mktemp -d) && PROGRESS_JSON_DIR="$review" bash scripts/update_progress.sh`,
     and require `stale == 0`, `structure-size == 0`, and `0` new
     `stack-cleanup` / `comment-*` regressions before committing.

## Active Backlog

### 1. Derived Class Structs & `structure-access` Reduction
- [ ] Create inheritance-embedded structs under `/ghidra-mcp/` for remaining
  instantiated `CEntity` / `CSMovedObject` / `CSMovedGeomModelObject` /
  `CIdealObject` / `CUIControl` subclasses using exact `operator new()` and
  vtable `+0x10` sizes from `progress/ShineEng-classes.csv`, reducing the
  `CIdealObject` (85) and `CEntity` (242) `structure-access` hotspots.
- [ ] Create or refine derived `OGLModelBase` structs in `RendOGL.dll` (9
  remaining `structure-access` sites) and remaining standalone vtable structs
  (`OGLImage`, `OGLPixelShader`, `OGLVertexProgram`, input/DirectSound buffers).
- [ ] Upgrade remaining raw `void *` / `void **` `+0x0` vtable pointers on
  structs once their matching vtable structs exist.

### 2. Non-Virtual ABI & Signature Hygiene
- [ ] Fix remaining non-virtual `stack-cleanup` mismatches (17 `ShineEng`, **0**
- [ ] Fix remaining non-virtual `stack-cleanup` mismatches (1 `ShineEng`: `10128cd0` `ProjectClippedDecalOntoWorld`, **0**
  `RendOGL`) after verifying disassembly `RET n` and entry register usage
  (distinguishing `__cdecl`/`__stdcall`/`__thiscall` from custom-register code).
- [ ] Review the remaining 117 locked `unknown`-CC functions in `ShineEng.dll`
  (non-`ECX` register reads, tail jumps, mixed returns, or ambiguous cases).
- [ ] Clear remaining `untyped-this` (929 `ShineEng`, 199 `RendOGL`),
  `generic-parameter` (762 `ShineEng`, 271 `RendOGL`), and `undefined-return`
  (1,637 `ShineEng`, 955 `RendOGL`) findings in batches.
- [ ] Clear remaining `untyped-this` (990 `ShineEng`, 232 `RendOGL`),
  `generic-parameter` (1,171 `ShineEng`, 464 `RendOGL`), and `undefined-return`
  (1,345 `ShineEng`, 758 `RendOGL`) findings in batches.

### 3. Globals & Callback Tables
- [ ] Type `pointer-cvar` (81 `ShineEng`, 17 `RendOGL`) and `undefined-global`
  (7 `ShineEng`, **0** `RendOGL`) entries; clean remaining `global-prefix`
  (5 / 2) and `shadowed-global` (2 / 3) warnings.
- [ ] Classify remaining `missing-callback` candidates (362 `ShineEng`, 21
  `RendOGL`, notably `.CRT$XCU` static initializer pointer tables) by table
  type, reporting DLL, RVA, evidence, candidate extent, and reason, and add
  verified `DATA` references where missing.

### 4. Subsystem-Wide Semantic Recovery
- [ ] Entity hierarchy, virtual methods and overrides (remaining subclasses).
- [ ] Collision traces, masks, surfaces and result structures.
- [ ] Movement modes, entity physics and time integration.
- [ ] Damage, knockback, hit locations and means of death.
- [ ] Network event packing and client dispatch.
- [ ] Console variable registration, parsing and numeric caches.
- [ ] Client effect allocation, update, rendering and retirement.
- [ ] Animation descriptors, frame events and completion callbacks.
- [ ] Renderer interfaces, vertex formats and submission paths.

### 5. Runtime Parity, Tooling & `AGENTS.md`
- [ ] Extend the staged original-versus-native runner (beyond
  [compare-ai.py](../scripts/compare-ai.py) and
  [test-gl-parity.py](../scripts/test-gl-parity.py)) to weapons, physics and
  client effects, recording DLL/asset identity, map, rules, inputs, seed, frame
  delta, clock and tolerance.
- [ ] Capture Sonic runtime fixtures (spawn/think times, stage transitions, 26
  probes, effective radius/damage, velocities, client wave bounces) across open
  space, enclosed rooms, sky, occlusion, direct hits, grounded/airborne targets,
  cloud center/edge, multiple frame deltas and both DM rules profiles.
- [ ] Verify static Sonic predictions: integer preparation delay, rounded
  horizontal amplitude and gamma, quake from effective damage, and cloud damage
  increasing with distance inside the radius.
- [ ] Add a scoped export-diff helper that selects addresses, types and enums by
  stable key, previews dependent rows, preserves unrelated work and detects
  concurrent changes before staging.
- [ ] Document session identity checks, cache invalidation, scoped commits,
  rename checks and static-vs-runtime evidence in [AGENTS.md](../AGENTS.md), and
  review the **always build** rule for a change-specific validation matrix.
