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
| Functions | 6,845 | 1,834 |
| Structs (`/ghidra-mcp/` vtable structs) | 374 (52) | 279 (18) |
| Enums | 74 | 56 |
| Exported vtables (slots) | 160 (3,662) | 52 (763) |
| Class / factory records (`ShineEng-classes.csv`) | 206 (100 nodes, 106 factories) | 0 (no RTTI in either DLL) |
| RE priority `high` | **0** | **0** |
| RE priority `review` | 2,220 | 649 |
| Virtual-method `stack-cleanup` mismatches | **0** | **0** |
| Non-virtual `stack-cleanup` mismatches | **0** | **0** |
| Locked `unknown`-CC functions (real / import thunks) | **0** / 28 | **0** / 35 |
| `structure-access` | 104 | 47 |
| `placeholder-field` | **0** | **0** |
| `pointer-stride` | **0** | **0** |
| `untyped-this` | 571 | 35 |
| `undefined-return` (non-EH remaining) | 1,130 (**0**) | 593 (**0**) |
| `generic-parameter` | 1,243 | 632 |
| Unnamed `FUN_*` / `thunk_FUN_*` | **0** | **0** |
| `pointer-cvar` / `undefined-global` | **0** / **0** | **0** / **0** |
| `missing-callback` | **0** | **0** |
| `shadowed-global` / `global-prefix` | **0** / **0** | **0** / **0** |
| `fallthrough` / `comment-*` errors | **0** | **0** |

> All `validate` checks outside `generic-parameter`, `untyped-this`, and MSVC
> EH `Catch@`/`Unwind@` `undefined-return` stubs are now **0 / 0** in both DLLs.
> Both DLLs also have **0** `FUN_*`/`thunk_FUN_*` unnamed functions, **0** real
> `unknown`-CC functions, **0** `placeholder-field` findings, and **0**
> `pointer-stride` findings.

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
  `sha256` and `change_token`. Live `update_progress.sh` checks both caches
  and warns on failure; set `SHINE_UPDATE_DECOMPILE_CACHE=1` to refresh stale
  caches first. Offline headless exports warn and skip the check. `ghidra_mcp.py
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
- **Locked `unknown`-CC cleanup:** `0` real non-EH remain in either DLL
  (only `28` `ShineEng.dll` and `35` `RendOGL.dll` DLL import thunks plus MSVC
  EH `Catch@`/`Unwind@` stubs remain `unknown`). `RendOGL 2003ced0`
  (`EffectorCompileLayer`) no longer hits `Type propagation algorithm not
  settling`. (Bison's generated `YYSTYPE[200]` stack parser
  `ParseNvRegisterCombinerScript` at `RendOGL 2004f330` still emits that
  warning.)
- **Section 1 reference note:** False splits at `1005fa60` (inside
  `CSBlasterSellObject::InitializeSonicSellProjectile`, `1005f970`) and
  `1011db50` (inside `ThinkWeaponSupersonic`, `1011daa0`) remain merged and are
  checked by [test-ghidra-mcp.py](../scripts/test-ghidra-mcp.py).

## Known Non-Issues & Ghidra MCP Guardrails

Do not spend turns trying to "fix" these:

- **`CUserCmd::aAngles` (`9` `array-access` in `ShineEng`):** Intentional 4-byte
  `MOV dword ptr` zeroing/copying of the 16-byte struct (including
  `ClientInputGetUserCommand` at `1001d310` once typed on `CClientInput *`);
  leave `CUserCmd` alone.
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
- **Valid array-cursor / union / base-embedding `structure-access` hits:**
  - `RendOGL`: `OGLEffectorLayer` (`19` in `200371c0` indexing `layers[1]`),
    `OGLRenderElementVtable` (`13` in `200233a0`) & `OGLModelBaseVtable` (`2` in
    `20013120`/`20013190`) calling derived slots through embedded base
    `pVtable`, `OGLModelBase` (`7` via shared `g_pCurrent_ogl_model` holding
    both BSP and SMD models), `OGLStride12Grid` (`1` in `2006d6f0`, MSVC
    `delete[]` cookie at `ptr - 4`), and table/sort sweeps
    (`OGLScriptKeyword` `2`, `OGLSmdActionFrameEvent` `1`,
    `OGLRenderKeyPointerPair` `1`, `OGLNamedColor` `1`).
  - `ShineEng`: `ClientInputButton` (`26`, `CClientInput::aButtons[16]`),
    `ShineCollisionPlane` (`16`, 12 synthetic box planes),
    `CPushedEntityState` (`14`, rollback stack cursor `pCVar5[-1]`),
    `CSmdActionSlot` (`10`, `aSlots[8]`), `CWaypointTargetDescriptor` (`7`,
    negative-offset links), table-end sentinel/stride sweeps
    (`BuiltInAIProcedureEntry` `6`, `CItemDef` `5`, `ClientMediaVariant` `4`,
    `CClientEngineState` `2`, `EntityFieldDescriptor` `1`), and derived
    `CEntity` (`12`)/`CIdealObject` (`1`) accesses where high P-code reuses or
    propagates base return types (`PickRandomEntityByTargetName`,
    `ServerAllocateIndexedObjectByType`, `ownerOrLinkedEntity`).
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
- [x] Added `/ghidra-mcp/SMapsLoop` (`0xd8` bytes, clearing 13 `RuleCvarList`
  `structure-access` hits across `10050a40`/`10050d00`/`10050f90`), typed all
  13 extended `FunctionDefinition` slots on `/ghidra-mcp/OGLProceduralBranchVtable`
  (`+0x40..+0x70`, `116` bytes), extended `/ghidra-mcp/OGLAllocatorVtable`
  (`12` → `20`B, clearing 2 hits), created `/ghidra-mcp/OGLTexCoordMod` union
  (`28`B) and retyped the remaining copy/tag cursors in `200371c0` to `uint *`
  (clearing all 29 `OGLTexCoordModHeader` hits → **0**), retyped `20058de0`
  `pOVar1` to `OGLEffectorHardwarePassEntry *` (`0x3c`B, `-1`), applied
  `adjust_pointer_offset` on `20076f50` `stage_config` (`OGLParticleSpray+0x18`,
  `-1`) and `2002d380` `waveform` (`OGLParticleMovementStage+0x4`, `-1`), typed
  `g_pConsole_window` (`1029d1f4`), `DAT_1029c79c`, `UIBuildWindowFromConfig`,
  and `g_pModal_message_dialog` (`1029d1fc`) as `UIFrameWindow *` (clearing all
  13 `UIWindow` hits → **0**), applied `adjust_pointer_offset` on `10059230`
  `pCVar1` (`CEntity+0x3a4`, clearing all 7 `CWorldAreaNode` hits → **0**),
  typed `100c26d0` `pCVar2` → `CIdealObjective *` (`-1`), `10069ad0` `pCVar1` →
  `CSMGMDoorObject *` (`-1`), `10093ea0`/`10094c80` flag pointers →
  `CSFlagObject *` (`-2`), fixed `CreateDoorTriggerVolumeEntity` (`100710f0`)
  to `void __thiscall (CSMGMDoorObject *)` (`RET 0`, clearing `stack-cleanup`),
  `1006e160`, `1006e510`, `10097460`, `100ed090`, and `2000f0d0` (total
  `structure-access`: `ShineEng` `148` → `104`, `RendOGL` `83` → `47`), and
  filled `OGLSceneRenderEntry::nLast_render_frame` (`+0x3f8`).
- [x] `RendOGL.dll` vtable, placeholder-field, pointer-stride, `FUN_*`, and
  `untyped-this` cleanup: created `/ghidra-mcp/OGLImageVtable` (`4`B) and 12
  `FunctionDefinition` slot types, typed `OGLPixelShaderVtable`,
  `OGLVertexProgramVtable`, and `OGLTerrainVtable` (`+0x40..+0x48`), typed
  `OGLImage::vtable`, `OGLPixelShader::pVtable`, `OGLVertexProgram::vtable`,
  renamed the 9 image vtable globals to `g_s*ImageVtable`, cleared all 4
  `placeholder-field` hits (`OGLEffectorManagerHeader` script maps,
  `OGLRenderElementBase::dwIs_surface_element`,
  `OGLCurveRenderElement::aUnused_gap_18`), fixed `2002d380` `pointer-stride`
  (`2` → `0`), renamed all 19 `.CRT$XCU` static-initializer `FUN_*` entries
  (`19` → `0`), and reduced `RendOGL` `untyped-this` (`140` → `68`).
- [x] `ShineEng.dll` raw vtables & `placeholder-field` sweep (`43` → `0`):
  created `/ghidra-mcp/{ShineClassHierarchyNodeVtable,ShineNamedCallbackNodeVtable,CWaypointClusterListVtable}`
  (`4`B each, typed `FunctionDefinition *` slots) and renamed `.rdata` vtables
  `1015cd00`, `1015bb54`, and `1015ba14` to `g_s*`; replaced
  `ShineSystemVtable::unknown_slots` with the 15 typed `FnCSys*` slots from
  `CSystemInterfaceVtable`; recovered `UIDesktopWindow` image descriptors
  (`sDesktop_image`, `sDesktop_tile0..5`, `bUse_tiled_desktop`,
  `nDesk_logo_model_handle`) and `UIFrameWindow` layout/callback fields; and
  filled/renamed every remaining `placeholder-field` across AI, navigation,
  client, gameplay, UI, and network structs in place with exact sizes verified
  and `0` `structure-access` regressions.
- [x] Added 13 inheritance-embedded derived class structs under `/ghidra-mcp/`
  in `ShineEng.dll` using verified vtable `+0x10` sizes (`CSAmmoItemObject`,
  `CSArmorItemObject`, `CSHealthItemObject`, `CSWeaponItemObject`,
  `CSPowerupItemObject` `0x504`, `CSAnyThingObject`/`CSTorchObject` `0x4ec`,
  `CSBoxObject` `0x4f8`, `CSMGMTrainObject`/`CSMGMWallObject` `0x7a0`,
  `CSAirCarLandingObject` `0x514`, `CSBoxStackObject` `0x4a4`,
  `CSTargetSpeakerObject` `0x4a8`), cleared the final 3 real `unknown`-CC
  functions (`100fa550`, `10133b00`, `101396b0`), and typed 48 verified
  in-bounds `ShineEng` `untyped-this` methods (`731` → `684` net).
- [x] `RendOGL.dll` final 3 `g_ap*` vtables, NV register-combiner & math
  structs, and `untyped-this` sweep (`68` → `35`, `generic-parameter` `657` →
  `632`): typed `20090658` → `g_sEffectorBaseVtable` (`OGLEffectorBaseVtable`,
  written by `EffectorAllocate`/`DestructEffector`), `200956e4` →
  `g_sGetWaveformCurrentValueVtable`, and `200956e8` →
  `g_sEvaluateWaveformWrapperAtGlobalTimeVtable` (`OGLWaveformEvalVtable`);
  added `OGLCombinerConstant`, `OGLGeneralCombinerOp`,
  `OGLGeneralCombinerPortionBody`, `OGLGeneralCombinerPortion`,
  `OGLGeneralCombinerStage`, `OGLGeneralCombinerProgram`, `OGLCombinerProgram`
  (with arrays flattened in place so `structure-access` stays at `47` and
  `pointer-stride` stays at `0`), `OGLVec3`, `OGLMatrix4x4`, `OGLByteRGBA`, and
  `OGLInternedNameHandle`; typed 33 verified in-bounds `RendOGL` methods.
- [x] `ShineEng.dll` raw `+0x0` vtable pointer upgrades (`11` upgraded strictly
  in place: `UITextEdit`, `CWin32JoystickDevice`, `CWin32MouseInputDevice`,
  `CDirectInputLightGunDevice`, `CBotInputController`, `CNavPathState`,
  `CReferenceMap`, `CDirectSoundBuffer`, `CDirectSound3DBuffer`,
  `CDirectSound3DListener`, `ShineEntityFactory`) and `31/32` `g_ap*` vtables
  typed & renamed to `g_s*` using `16` new vtable structs (`ShineEng` vtable
  structs `36` → `52`).
- [x] `ShineEng.dll` `untyped-this` sweep (`684` → `571`) & remaining
  vtable-verified `ShineClassHierarchyNode` derived structs: added `11`
  UI/subsystem structs (`CPointerArray`, `CConfigFile`, `CAviRecorder`,
  `CDirectInputManager`, `CWin32TrackerDriver`, `CMemoryPool`, `CCommandBuffer`,
  `UIControl`, `CShineObject`, `CIdealExtendedData`, `CWorldEvent`), `10`
  inheritance-embedded hierarchy structs (`CSServiceObject`,
  `CSTeleporterDestObject`, `CSPathCornerObject`, `CSSSonicSellObject`,
  `CSEntityObject`, `CSTeleportTriggerObject`, `CSMGMButtonObject`,
  `CSMGMRotateObject`, `CReferenceMapPoint`, `CReferenceMapPointCluster`), and
  typed `113` verified in-bounds methods (including all `21` `Kran*` methods on
  `CSMGMCranObject`).
- [ ] Remaining `ShineClassHierarchyNode` classes without custom vtables or
  verified factory `operator new` sizes (current `structure-access` floor is
  `104` in `ShineEng` and `47` in `RendOGL`, dominated by the documented valid
  array-cursor/union/base-embedding cases above).
- [ ] Optional further `RendOGL` `OGLModelBase` / `CCurvWorld` struct recovery
  (remaining `9` `g_pCurrent_ogl_model` sites and `CCurvWorld` `20033740..20035850`).
- [ ] Remaining non-vtable raw `+0x0` placeholders (`EngineInlineModel`,
  `UIElementGeometry`, cross-DLL `EngineSlvBspCollisionFields::pBsp_vtable`, and
  unreferenced `ShineAiCallbackRegistration`).

### 2. Non-Virtual ABI & Signature Hygiene
- [x] Fix remaining non-virtual `stack-cleanup` mismatches (**0** `ShineEng`,
  **0** `RendOGL`). `ProjectClippedDecalOntoWorld` (`10128cd0`) is now typed as
  `int __thiscall (CWorldCollision *, ...)` with 7 stack params (`RET 0x1c`),
  clearing 5 bogus `unaff_*` locals in `ClientProjectSurfaceMark` (`1000ad30`).
- [x] Fix clean non-EH locked `unknown`-CC functions (`61` → `3` real
  `ShineEng` functions + `28` DLL import thunks, `0` new `stack-cleanup`
  mismatches) and name all `373` remaining `FUN_*` / `thunk_FUN_*` static
  initializers & thunks (`373` → `0`; `100%` of non-EH functions named in both
  DLLs).
- [x] Clear all non-EH `undefined-return` functions (**0** `ShineEng`, **0**
  `RendOGL`; remaining `1,130` `ShineEng` and `593` `RendOGL` findings are all
  MSVC EH `Catch@`/`Unwind@` stubs).
- [ ] Clear remaining `untyped-this` (`571` `ShineEng`, `35` `RendOGL`) and
  `generic-parameter` (`1,243` `ShineEng`, `632` `RendOGL`) findings in batches.

### 3. Globals & Callback Tables
- [x] Clear all `pointer-cvar` (**0** / **0**), `global-prefix` (**0** / **0**),
  `undefined-global` (**0** / **0**), `shadowed-global` (**0** / **0**), and
  `missing-callback` (**0** / **0**):
  - Converted all `81` `ShineEng` + `17` `RendOGL` `pointer-cvar` globals to
    `/ghidra-mcp/ShineConsoleVariable` (40B), preserving inner plate comments
    on parent cvars and updating active doc references.
  - Added `/ghidra-mcp/AIIndexedFloatEntry` (`12`B) and typed
    `g_aCtfMainFloatTable` (`[4]`) and `g_aCtfCommanderFloatTable` (`[18]`).
  - Renamed `g_flSky_lightning_dir` (`204ff3d8`) → `g_aflSky_lightning_dir` and
    updated `docs/handoff-completed/EFFECTOR-PROCEDURES-HANDOFF.md`.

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
