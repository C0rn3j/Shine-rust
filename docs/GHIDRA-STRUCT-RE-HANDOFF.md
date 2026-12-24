# Ghidra Struct Reverse-Engineering Handoff

Date: 2026-12-19
Repo HEAD (before this doc): `4cfebe1` (`chore: Update progress`)
Ghidra Project: `Hired team trial gold` (via `ghidra-htt` MCP)
Programs:
- `/ShineEng.dll` (`Bin/ShineEng.dll`, SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`)
- `/RendOGL.dll` (`Bin/RendOGL.dll`, SHA-256 `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`)

## 1. Current Status (Freshly Exported CSVs)

Computed directly from `progress/ShineEng-structs.csv` and `progress/RendOGL-structs.csv` (matching commit `4cfebe1`):

| DLL | `/ghidra-mcp/*` Structs | Total Fields | Remaining Unknown / Reserved | Named % |
| --- | ---: | ---: | ---: | ---: |
| `ShineEng.dll` | 118 | 1,618 | **62** | **96.17%** |
| `RendOGL.dll` | 206 | 1,877 | **56** | **97.02%** |

*(Counting rule: field names containing `unknown`, `field_`, `unnamed`, or `reserved`, case-insensitive. Some `nReserved_*` slots are already verified zeroed/unused header slots rather than active unknowns.)*

Both `/ShineEng.dll` and `/RendOGL.dll` are saved cleanly in Ghidra (`save_all_programs` succeeded after every milestone).

## 2. Work Completed in This Session

### A. `ShineNative` Git Commits on `main`
- `0169ab9` `fix(blood): match OG animated air blood/oil burst behavior`
  - Added `AirBloodSpriteState` / `evaluate_air_blood_sprite` matching OG `flags = 0x612` (`1.0s` duration, sequential 5-frame cycle, radius `20.0 + age * 60.0`, static per-burst roll in `[-360°, +360°]`, linear alpha fade, Z drift `-frac * 50.0`).
  - Updated all 3 blood/oil spawn sites in `src/frontend/sdl3_window/player_loop.rs` from `ttl: 0.5` to `ttl: 1.0`.
  - Added unit test `air_blood_sprite_animates_expands_fades_and_sinks`.
- `ce4eef5` `fix(hud): format passive MOD obituary strings as victim -> attacker`
  - Fixed swapped frag/obituary formatting in `player_loop.rs` (`Strings.ini` `MOD2..MOD17` are passive voice expecting `<victim> <MOD> <attacker>`).
- `4cfebe1` `chore: Update progress`
  - Re-exported `progress/RendOGL-structs.csv` and `progress/ShineEng-structs.csv` from Ghidra.

### B. `/ShineEng.dll` Ghidra Annotations & New Functions

#### 6 Newly Created & Named `CDirectSoundBackend` Functions
Previously undefined code referenced from vtables `0x1015bfd4` and `0x1015bfd0`:
- `0x10134a00` → `DirectSoundBackendStartup`
- `0x10134a40` → `DirectSoundBackendClearBuffer`
- `0x10134b60` → `DirectSoundBackendGetDmaPosition`
- `0x10134bb0` → `DirectSoundBackendUpdate`
- `0x10134de0` → `DirectSoundBackendTransferPaintBuffer`
- `0x10135000` → `DirectSoundBackendDeletingDestructorThunk` (multiple-inheritance thunk shifting `this` by `-0x2064`)

#### Struct Fixes & Plate Comments
- **`CCObject`** (size `1024` preserved):
  - Verified in `ClientTransitionSnapshotObjectState` (`0x1000df10`) that `+0x000..+0x0af` and `+0x0b0..+0x15f` are two embedded `CEntityNetState` structs (`0xb0` = 176 bytes copied verbatim on transition).
  - `nField_3b6` (`+0x3b6`) → `short nPending_weapon_id` (`-1` on weapon change, `(short)(char)bWeapon_switch` on switch).
  - `flAnim_event_elapsed_time` (`+0x390`) → `float flPrev_origin_x` (verified in `ClientUpdatePlayerObjectEffects` `0x1000fa80`: computes `aVelocity` from `render_origin - {+0x390, +0x394, +0x398}`).
- Plate comments added:
  - `0x1000df10` `ClientTransitionSnapshotObjectState`
  - `0x1000fa80` `ClientUpdatePlayerObjectEffects`
  - `0x10017480` `ClientUpdateBouncingModelObject`

*(Earlier in the same session, prior to the compact boundary: `ClientCreateSpriteEffect` prototype fix, `CCObject::bLight_style` / `pLight_flare_instance`, globals `g_nApp_active`, `g_nApp_minimized`, `g_nGame_paused`, `g_nStereo_enabled`, `g_flStereo_eye_separation`, `g_nDraw_hud_enabled`, `g_nDraw_render_overlay`, `g_nDirectSound_first_init`, and plate comments across sprite/DSound paths.)*

### C. `/RendOGL.dll` Ghidra Annotations & New Functions

#### 11 Newly Created & Named Render Element Virtual Methods
Previously undefined code referenced from render-element vtables:
- `OGLSkyZoneRenderElement` (vtable `0x200906a8`):
  - `0x20032290` → `ActivateSkyZoneRenderElement` (copies `aOrigin` at `+0x18..+0x23` from `surface +0x40..+0x48` and sets `DAT_2049deb8`)
- `OGLWorldModelRenderElement` (vtable `0x2008fa70`):
  - `0x200322d0` → `CullAndQueueWorldModelRenderElement`
  - `0x20032350` → `EmitWorldModelRenderElementBatch` (`1674` bytes)
- `OGLFaceRenderElement` (vtable `0x2008fab0`):
  - `0x20030fd0` → `ComputeFaceRenderElementCenter`
  - `0x200310d0` → `QueueFaceRenderElement`
  - `0x20031260` → `QueueFaceRenderElementWithDlights`
  - `0x20031420` → `AccumulateFaceRenderElementLightMask`
  - `0x200314f0` → `EmitFaceRenderElementBatch` (`2927` bytes)
- `OGLCurveRenderElement` (vtable `0x2009008c`):
  - `0x20029df0` → `AccumulateCurveRenderElementLightMask`
  - `0x20029d00` → `QueueCurveRenderElement`
  - `0x20029be0` → `QueueCurveRenderElementWithDlights`

#### Structs Completed to 0 Unknowns
- **`OGLEffectorRegistry`** (size `44`):
  - `published_count_unknown` (`+0x04`, `0x2049ec0c`) → `int nArray_count` (`TArray<OGLEffector*>` count field; separate from `active_high_water` at `+0x20`).
  - `unknown_0c` (`+0x0c`, `0x2049ec14`) → `OGLEffector *pShadow_volume_effector` (`<Stencil Shadow>` from `EffectorsInitializeDefaultsAndSystemScripts` `0x20036b50`).
- **`OGLSmdPoseSlot40`** (size `64`, identical to `OGLSmdActionSlot` / `CSmdActionSlot`):
  - `unknown_34` (`+0x34`) → `OGLSmdActionFrameEvent *pFrame_events` (formerly `pUser_data`)
  - `unknown_38` (`+0x38`) → `void *pCompletion_callback`
- **`OGLTextureSequenceLinks`** (size `16`):
  - `unknown_c4` (`+0x08` / `OGLTextureInfo+0xc4`) → `void *pBatch_list_head`
  - `unknown_c8` (`+0x0c` / `OGLTextureInfo+0xc8`) → `void *pBatch_list_tail`
  - Verified in `PrepareAnimatedBlendedPolygonRenderElement` (`0x20030670`).
- **`OGLResourceFileHandle`** (size `1036`):
  - `unknown04` (`+0x04`) → `void *pFallback_handle`
  - `unknown08` (`+0x08`) → `uint nFallback_out_param`
  - Verified in `OpenResourceFile` (`0x200851b0`) & `ResourceFileFallbackOpenStub` (`0x20084e10`).
- **`OGLTerrainSectorSampleAux`** (size `16`):
  - `unknown_0e`, `unknown_0f` → `bPad_0e`, `bPad_0f` (unused upper bytes of 4-byte stack temporary in `InitializeTerrainSectorFromHeightMap` `0x200251a0`).
- **`OGLTerrainSector`** (size `120`):
  - `unknown77` (`+0x77`) → `bPad_77` (trailing struct alignment byte).
- **`SmaDiskKeyFrame32`** (size `32`):
  - `unknown_02` (`+0x02`) → `wPad_02` (2-byte alignment pad between `short` and `uint`).
- **`SmaDiskParameter72`** (size `72`):
  - `unknown_21` (`+0x21`) → `aPad_21` (3-byte alignment pad between `uchar` and `uint`).
- **`OGLLightMaterial`** (size `208`):
  - `nUnknown_44` (`+0x44`) → `int nSide_mode` (`0=Front, 1=Back, 2=Both`, verified in `EffectorCompileDeclaredLightMaterial` `0x2003a0d0`).
- **`OGLParticleSpray`** (size `708`):
  - `nUnknown_0c` (`+0x0c`) → `int nReserved_0c` (matches `OGLRenderElementBase::dwReserved_0c`).
- **`OGLRenderElementBase`** (size `24`):
  - `unknown_0c` (`+0x0c`) → `dwReserved_0c` (zeroed on element construction/clone; `1` in `CloneRenderElementType1`).
  - `unknown_10` (`+0x10`) → `uint dwDlight_mask` (cleared on queue, OR-accumulated for dynamic lights).
  - `unknown_14` (`+0x14`) → `int nDlight_frame` (per-frame stamp guarding reset of `dwDlight_mask`, double-confirmed in `QueueFaceRenderElementWithDlights` and `QueueCurveRenderElementWithDlights`).

#### Additional Cross-Struct Fixes
- **`SmdEntityWeaponFields`** (size `948`):
  - `aUnknown_0b0` (`+0x0b0`, 60 bytes) → `aNext_state_head_0b0`
  - `aUnknown_13c` (`+0x13c`, 36 bytes) → `aNext_state_tail_13c`
  - `flAnim_event_elapsed_time` (`+0x390`) → `flPrev_origin_x`
- **`OGLSceneRenderEntry`**:
  - `nField_3b6` (`+0x3b6`) → `short nPending_weapon_id`
- **`OGLTextureLayerTexgen`** (size `4`):
  - `unknown_0e` (`+0x02`) → `uchar bIs_lightmap` (verified in `EffectorFindOrCreate` `0x200391b0` and `DrawEffectorLayerIndexedTriangles` `0x200726f0`).

Plate comments added: `0x20036ca6`, `0x20030670`, `0x2003a0d0`, `0x20032290`.

*(Earlier in the same session, prior to the compact boundary: created `/ghidra-mcp/OGLRenderSprite`, typed `OGLRenderFrameInput.ppSprites`, finished `OGLBspSubmodel`, removed `OGLSceneRenderEntry::aUnknown_3c0[32]`, retyped `OGLFaceRenderElement::pVertex_aux_array`.)*

## 3. Verified Read-Only / Dead Fields (Do Not Waste Time Re-Checking)

These fields were checked in their primary loaders/ctors/parsers and are **confirmed unread/unwritten** there:
- **`ShineEng.dll`**:
  - `CSFlagObject` (`0x468..0x4e8`): inherited base fields initialized in `CSMovedObject::ConstructServerItemObjectBase` (`0x10067f70`).
  - `CSSoundEmitter` (`nUnknown_468`, `nUnknown_46c`): inherited base fields from `CSMovedObject::ConstructServerTriggerOrMoverBase`.
  - `ShineArchivedTextureHeader` (`unknown_2c`, `unknown_50`, `unknown_58`, `unknown_5c`): unread by `LoadTextureFromArchiveOrImage` (`0x2007e450`).
  - `OGLRenderFrameInput` (`nUnknown_10`, `nUnknown_88`, `aUnknown_a4`): 0 direct global xrefs in both DLLs (`0x101ea778`, `0x204be2f8`).
  - `ShineCdAudioState` (`unknown_80` / `0x103b1a38`): 0 direct xrefs; untouched by `MciInitializeCdAudio`, `MciQueryDiscAndTrackCount`, `MciCdConsoleCommand`.
  - `ShineMasterListEntry` (`unknown_0080`, `unknown_00c8`): untouched by `NetworkPollMasterListResponses` (`0x10005670`) and `UIServerBrowserUpdateMasterRows` (`0x1002ff70`).
  - `CClientSnapshot::nField_6e0`: copied from `DAT_101ec614` (only 1 xref in DLL).
  - `CMaterial::nUnknown_60`: zeroed in `MaterialFindOrCreateByName` (`0x10025e60`), untouched by `EffectorCompileMaterial` (`0x2003a3a0`).
  - `CA3DSoundChannel::flUnknown_40`: untouched by `SyncA3DSoundChannelWithEntity` (`0x101394b0`) and `UpdateA3DChannelVolume` (`0x101396b0`).
  - `CSoftwareSoundMixer::nUnknown_1c`, `CSoftwareSoundChannel::nUnknown_20`: untouched by `SoftwareSoundMixerPlay`, `UpdateSoftwareSoundDmaSamplePosition`, `MixAndClampSoftwareSoundChannel`.
  - `CRealShineApp::nUnknown_04`: untouched by `CRealShineApp_construct` (`0x1013b780`).
  - `ShineScoreboardEntry::dwUnknown_104`: unreferenced in `ClientDrawScoreboardAndRequestScores` (`0x1001fc90`) and `CClientParse_mfParseServerMessage` (`0x1001edd0`).
- **`RendOGL.dll`**:
  - `OGLImage::unknown10`: unused in `ConstructPcxImageFromMemory`, `ConstructDdsImageFromMemory`, `ConvertImageToTexturePayload`.
  - `OGLFinalCombiner::unknown14`: unused in `OpenGLApplyFinalCombinerInputs` (`0x200542b0`).
  - `OGLTexCoordModTurbulence` (`nReserved_04`, `nReserved_18`): untouched by `EffectorCompileTexCoordTurbulence` (`0x2003bc80`).
  - `OGLBspDiskTextureInfo50`/`51` (`unknown_24`) and `OGLBspTextureInfo` (`unknown_20`): untouched by `LoadBspTextureInfo` (`0x20010150`).
  - `OGLSkyZoneRenderElement::aUnknown_18[52]`: bytes `+0x18..+0x23` (`12` bytes) are **verified `float aOrigin[3]`** (set in `ActivateSkyZoneRenderElement` `0x20032290`); rest of the 52 bytes (`+0x24..+0x4b`) not yet traced.

## 4. Complete Remaining Unknowns Inventory

### `/ShineEng.dll` (62 total)
| Struct | Count | Remaining Fields |
| --- | ---: | --- |
| `CSFlagObject` | 9/16 | `aUnknown_468@1128`, `flUnknown_4cc@1228`, `flUnknown_4d0@1232`, `flUnknown_4d4@1236`, `dwUnknown_4d8@1240`, `flUnknown_4dc@1244`, `flUnknown_4e0@1248`, `flUnknown_4e4@1252`, `dwUnknown_4e8@1256` |
| `CWaypointClusterEntry` | 6/8 | `nField_00@0`, `nField_04@4`, `nField_08@8`, `nField_0c@12`, `nField_10@16`, `nField_14@20` |
| `CDirectSoundBackend` | 4/12 | `nUnknown_2068@8296`, `nUnknown_2070@8304`, `nUnknown_2084@8324`, `nUnknown_2088@8328` |
| `ShineArchivedTextureHeader` | 4/11 | `unknown_2c@44`, `unknown_50@80`, `unknown_58@88`, `unknown_5c@92` |
| `OGLRenderFrameInput` | 3/33 | `nUnknown_10@16`, `nUnknown_88@136`, `aUnknown_a4@164` |
| `CCObject` | 2/64 | `nField_3c0@960`, `unknown_last_byte@1023` |
| `ShineNetworkSocket` | 2/36 | `unknown_0038@56`, `unknown_tail@172447` |
| `CIdealWorld` | 2/31 | `nUnknown_004@4`, `nUnknown_2a88@10888` |
| `ShineMasterListEntry` | 2/11 | `unknown_0080@128`, `unknown_00c8@200` |
| `CSSoundEmitter` | 2/10 | `nUnknown_468@1128`, `nUnknown_46c@1132` |
| Single-unknown structs (26) | 26 | `CClientGame::nField_0000`, `CSoftwareSoundMixer::nUnknown_1c`, `CA3DSoundChannel::flUnknown_40`, `CSoftwareSoundChannel::nUnknown_20`, `CRealShineApp::nUnknown_04`, `ShineCdAudioState::unknown_80`, `UIWrappedTextList::unknown_000`, `CIdealObjective::aUnknown_c8`, `UITextList::unknown_000`, `UIChoiceItem::unknown_10`, `CWorld::nUnknown_004`, `CMaterial::nUnknown_60`, `CClientSnapshot::nField_6e0`, `ShineResourceDirectoryEntry::unknown_5c`, `CWaveOutSoundBackend::aReserved_2074`, `UIKeyBindingControl::unknown_000`, `ShineScoreboardEntry::dwUnknown_104`, `IdealBucketEntry::unknown_17`, `ClientDynamicLight::aUnknown_1c`, `ShineTypedFieldDescriptor::unknown_0c`, `ShineScheduledNetworkCallback::unknown_04`, `ShineResourceHeader::unknown_08`, `CIdealCircumstance::nField_10c`, `ShineSystemVtable::unknown_slots`, `MenuPreviewModelBounds::unknown`, `CSmdModelAnimState::pReserved` |

### `/RendOGL.dll` (56 total, including `Reserved` slots)
| Struct | Count | Remaining Fields |
| --- | ---: | --- |
| `SmdEntityWeaponFields` | 3/59 | `aUnknown_02c@44`, `dwUnknown_36c@876`, `aUnknown_380@896` |
| `OGLRenderFrameInput` | 3/33 | `nUnknown_10@16`, `nUnknown_88@136`, `aUnknown_a4@164` |
| `SlvDiskSurfaceKeyFields` | 2/23 | `aUnknown_30@48`, `nUnknown_78@120` |
| `OGLSceneRenderEntry` | 2/20 | `nField_3c0@960`, `nUnknown_408@1032` |
| `OGLVertexProgram` | 2/18 | `unknown48@72`, `unknown58@88` |
| `OGLStripMesh` | 2/15 | `unknown44@68`, `unknown60@96` |
| `OGLProceduralBranchDetailMesh` | 2/13 | `nUnknown_1c@28`, `nUnknown_28@40` |
| `OGLLightFlareInstance` | 2/12 | `nReserved_0c@12`, `aUnknown_10@16` |
| `OGLSmmModel` | 2/9 | `aUnknown_168@360`, `nUnknown_174@372` |
| `OGLTexCoordModTurbulence` | 2/7 | `nReserved_04@4`, `nReserved_18@24` |
| `OGLTexCoordTurbulence` | 2/4 | `unknown04@4`, `unknown18@24` |
| `OGLEffectorManagerHeader` | 2/3 | `unknown_00@0`, `unknown_04@4` |
| Single-unknown structs (30) | 30 | `OGLRenderer::unknown_last_byte`, `OGLTerrain::nUnknown_0030`, `OGLParticleSpray::nReserved_0c`, `OGLGlassProcedure::unknown_software_mode`, `OGLCurveRenderElement::aUnknown_18`, `OGLBspSurfaceLightmap::aUnknown_00`, `OGLWorldModelRenderElement::nUnknown_54`, `OGLImage::unknown10`, `OGLFaceRenderElement::nUnknown_48`, `CMaterial::nUnknown_60`, `OGLResourceEntry::unknown5c`, `OGLResourceCacheEntry::unknown41c`, `OGLPixelShader::dwUnknown48`, `OGLLightmapStyleGeometry::unknown_24`, `OGLFinalCombiner::unknown14`, `OGLWorkVertex32::unknown_14`, `OGLSpriteViewOcclusion::unknown_28`, `OGLRenderElementBase::dwReserved_0c`, `OGLObjectTransformState::aUnknown_48`, `OGLDynamicLight::unknown1c`, `OGLResourceDiskHeader::unknown08`, `OGLBspTextureInfo::unknown_20`, `OGLTextureLayerTexgen::unknown_0f`, `OGLTexCoordStretch::unknown18`, `OGLSmmMeshRenderElement::nUnknown_18`, `OGLSmdModelAnimState::pReserved`, `OGLBspDiskTextureInfo51::unknown_24`, `OGLBspDiskTextureInfo50::unknown_24`, `OGLSkyZoneRenderElement::aUnknown_18`, `OGLAnimPolyBlendRenderElement::nUnknown_88` |

## 5. Best Next Steps

1. **Extract `OGLSkyZoneRenderElement::aOrigin[3]`** cleanly at `+0x18..+0x23` (splitting `aUnknown_18[52]` into `float aOrigin[3]` + `uchar aUnknown_24[40]`).
2. **Trace `SmdEntityWeaponFields::aUnknown_380` / `dwUnknown_36c` and `CCObject::nField_3c0`** by inspecting weapon/fire/footstep/snapshot functions in `ShineEng.dll` (remember `ClientResetSnapshotObjectInterpolation` sets `field_0x380 = 0x20` and `field_0x36c = 0`).
3. **Continue discovering undefined vtable methods** in `RendOGL.dll` and `ShineEng.dll` — the pattern that produced 17 new functions this session is:
   - Read vtable memory via `read_memory`.
   - Call `create_function` on any slot address where `force_decompile` says `Function not found`.
   - Decompile, inspect struct field accesses, rename with `rename_function`, annotate structs with `modify_struct_field`, and save with `save_all_programs`.
4. **High-value unexamined structs**:
   - `CWaypointClusterEntry` (6/8) — locate cluster builder/reader referencing `0x1c` stride in `ShineEng.dll`.
   - `CIdealObjective::aUnknown_c8`, `CIdealCircumstance::nField_10c`, `CIdealWorld` (`nUnknown_004`, `nUnknown_2a88`).
   - `OGLProceduralBranchDetailMesh` (`nUnknown_1c`, `nUnknown_28`) and `OGLTerrain::nUnknown_0030` in `RendOGL.dll`.
   - `UIKeyBindingControl`, `UITextList`, `UIWrappedTextList`, `UIChoiceItem` in `ShineEng.dll`.
   - `OGLStripMesh` (`unknown44`, `unknown60`) and `OGLVertexProgram` (`unknown48`, `unknown58`) in `RendOGL.dll`.
5. **Refactor `CSFlagObject` / `CSSoundEmitter` inheritance** in Ghidra (optional): create a proper `CServerItemObjectBase` (`0x468..0x4eb`, 132 bytes) matching `CSMovedObject::ConstructServerItemObjectBase` (`0x10067f70`), replacing `CSFlagObject`'s 9 raw unknown fields with a typed base struct.

## 6. Ghidra MCP Notes & Gotchas (from `AGENTS.md`)

- Always pass `program: "/ShineEng.dll"` or `program: "/RendOGL.dll"` on every MCP call.
- Prefer `modify_struct_field` / `add_struct_field` / `remove_struct_field` over `recreate_struct` (which breaks cross-references into `/-BAD-`).
- Keep equal byte sizes when retyping fields in packed structs, and verify total struct size with `get_struct_layout`.
- Move any newly created structs into `/ghidra-mcp` via `move_data_type_to_category`.
- Always call `save_all_programs` after Ghidra edits.
- Re-export CSVs via `progress/update_progress.sh` (or the documented workflow in `progress/README.md`) when committing a progress milestone.
