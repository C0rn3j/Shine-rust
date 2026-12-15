# Ghidra Reverse-Engineering Handoff

## Project & MCP State

- **Ghidra project**: `Hired team trial gold` (`/home/c0rn3j/_MOUNT_AI/HTT/Hired team trial gold.gpr`)
- **MCP server**: `ghidra-htt` (Unix socket `/run/user/1000/ghidra-mcp/ghidra-1739246.sock`, port `8089`)
- **Open programs**:
  - `/ShineEng.dll`: **5,123** functions (`0` unnamed non-thunks, `0` unnamed thunks, `0` `*Vtable*` placeholders), **`0` `*Partial` structs remaining** (saved cleanly via `save_all_programs`).
  - `/RendOGL.dll`: **1,751** functions (`0` unnamed non-thunks), **`270`** `/ghidra-mcp` data types, **`0` `*Partial` structs remaining** (including removal of the `//ghidra-mcp/OGLBspFogVolumePartial` naming artifact; saved cleanly via `save_all_programs`).
  - `/Shine.exe`: unmodified `version 1`.

## Hard Rules / Pitfalls

- Always pass `program="/ShineEng.dll"` (or `"/RendOGL.dll"`) explicitly on `ghidra-htt` calls and run `save_all_programs` before ending a session.
- **Never** modify `Bin/` or `NMG/HTT/` binaries on disk, and **do not** edit `progress/ShineEng.csv` or `progress/RendOGL.csv` unless explicitly requested.
- **Never** create new functions at raw `func_0x...` / `LAB_...` addresses that Ghidra did not auto-define (preserve the `5,123` / `1,751` function counts aligned with `progress/*.csv`).
- `set_function_prototype` rejects `const char *` and sometimes `FILE *`; use `char *` and `void *`.
- For `__thiscall` / `__fastcall` member functions, follow `set_function_prototype` with `set_function_this_type(this_type="ClassName *")` so the decompiler emits typed `this->field` accesses.
- `resize_struct` requires `name=` (not `struct_name=`); `get_struct_layout` requires `struct_name=`.
- When retyping an existing struct field, use `modify_struct_field` (calling `add_struct_field` with an existing field name fails with `Duplicate field`).

---

## Core Engine Globals (`/ShineEng.dll`)

- `101ebcd0`: `CClientEngineState` (`g_client_engine_state`; `+0x8cc` = `nDemo_playing` `101ec59c`, `+0x914` = `nSignon_stage_914` `101ec5e4`, `+0x948` = `CClientSnapshotState`)
- `101ec5e8`: `ShineNetworkSocket *` (`g_pClientConnection`)
- `102a7b88`: `CServer` (leave untyped globally; `102a7bb0` = `+0x28` entity hash buckets, `102a83c0` = `pObject_table`, `10337a08` = `flMatch_time`, `10337e70` = `nNum_edicts`)
- `1032c44c`: `CWorld` (`102a7b88 + 0x848c4`)
- `103a9968`: Global trace workspace
- `10460ad8`: `CClient *` (`g_pCurrentClient`)
- `1046a3a0`: `CConsole`

---

## Key Typed Structs in `/ShineEng.dll` (`0` `*Partial` remaining)

### Entities & Movers
- `CEntity` (`1,128` bytes / `0x468`): Decoded from `CSObject` reflection table (`10175990..10175e80`) and 39-slot vtable (`10157728`).
- `CSMovedGeomModelObject` (`1,952` bytes / `0x7a0`, embeds `CEntity`): `aMove_dir`, `aPos1`, `aAngles1`, `aPos2`, `aAngles2`, `flSpeed_up`, `flAccel`, `flDecel`, `flDistance`, `flWait`, `nMove_state`, `flLip`, `flLip_key`, `pMover_list_prev`/`next`, `pszSound_run`/`stop`/`start`/`idle`/`locked`, `flLocked_sound_delay`.
- `CSMGMDoorObject` (`1,956` bytes / `0x7a4`, embeds `CSMovedGeomModelObject` + `pszModel_name` at `0x7a0`).
- `CSMGMRotDoorObject` (`1,960` bytes / `0x7a8`, embeds `CSMGMDoorObject` + `nRotDoor_field_7a4` at `0x7a4`).
- `CItemDef` (`100` bytes / `0x64`, table at `10189c08`): All 17 fields mapped (`pClassname`..`nWeapon_flag`).

### Client State, Snapshots, UI & Sprites
- `CEntityNetState` (`176` bytes / `0xb0`): Wire/snapshot entity state.
- `CPlayerState` (`1,660` bytes / `0x67c`): Decoded from 52-entry delta table (`10168d10..10169050`).
- `CCObject` (`1,024` bytes / `0x400`, graduated from `ClientObjectObservedPartial`): Embeds `CEntityNetState` at `0x00..0xaf`, plus `aLight_color_rgba` (`0x24`), `dwRender_flags` (`0x20`), `dwEffects` (`0x38`), `bModel_index`, `bWeapon`, `aRender_axis` (`0x16c`, `float[9]`), `dwFlags_350`, `flEffect_start_time` (`0x35c`), `flEffect_decay_rate` (`0x364`), `flFire_time`, `dwAnim_flags` (`0x3ac`), `bWeapon_bone_index`, `bWeapon_attach_flag`, `nWeapon_id`, `nField_3b6`, `snapshot_interpolate`.
- `ClientDynamicLight` (`56` bytes / `0x38`, graduated from `ClientRecord38Partial`): `aOrigin`, `aColor_rgb`, `flRadius`, `dwFlags_34` (max 32/frame).
- `CClientSnapshot` (`1,764` bytes / `0x6e4`), `CClientSnapshotState` (`598,892` bytes / `0x9236c`), `CClientEngineState` (`603,624` bytes / `0x935e8`), `CClientActiveSnapshot` (`46,804` bytes / `0xb6d4`).
- `CClientGame` (`272,984` bytes / `0x42a58`): `pDlights` (`0x11a4`, `ClientDynamicLight *`), `nNum_dlights` (`0x11a8`), `nMax_dlights` (`0x11ac`), `pActive_sprites_head`/`tail` (`0x11b8..0x11bc`), `ppClient_objects` (`0x2b450`), `pView_player_entity` (`0x2b45c`), `ppVisible_objects` (`0x2b4dc`), `aActive_snapshots[2]` (`0x2b590`), `CPlayerState predicted_ps` (`0x42360..0x429dc`), `nClient_num` (`0x42a54`).
- `ClientSpriteObject` (`308` bytes), `ShineScoreboardEntry` (`284` bytes), `ShineMasterListEntry` (`240` bytes; `nPing_ms` at `0xe8`, `player_count`/`max_players` at `0xc0..0xc4`).
- **UI & Input**: `UIElementGeometry` (`20` B), `UIImageDescriptor` (`88` B), `UIChoiceItem` (`40` B), `UITextList` (`364` B), `UIWrappedTextList` (`368` B), `UITextEdit` (`1,320` B, with `caret_bg_image`/`selection_bg_image`), `UIKeyBindingControl` (`1,636` B), `UIWindow` (`1,612` B), `CommandMenuInput` (`1,592` B).

### Resources, Network, System, Audio & Collision
- `ShineResourceHeader` (`20` B), `ShineResourceDirectoryEntry` (`96` B), `ShineArchivedTextureHeader` (`108` B).
- `ShineNetworkSocket` (`172,448` B / `0x2a1a0`): Absorbed `ShineSocketPartial` and `ShineClientConnectionPartial`; added `dConnect_time` (`0x08`), `dLast_message_time` (`0x10`), `nCan_send` (`0x24`), `nSend_next` (`0x28`), `nLoopback_or_mode` (`0x40f4`).
- `ShineRendererInterfaceStartup` (`200` B): Cross-verified with `/RendOGL.dll` `PackageRenderConstructor` (`2007c570`), including outputs `pfnModel_load_callback..pEffector_registry_count_address` (`+0xac..+0xc4`).
- `ShineSystemDriver` (`4` B), `ShineSystemVtable` (`72` B; added `pError_formatted` `0x40`, `pFatal_error_formatted` `0x44`), `ShineTypedFieldDescriptor` (`20` B), `ShineCdAudioState` (`136` B).
- `SoundEntry` (`112` B), `ShineCollisionPlane` (`20` B), `ShineCollisionSurface` (`48` B).

### AI / Ideal System
- `CIdealWorld` (`10,892` B), `CIdealObject` (`124` B), `CIdealObjective` (`288` B, Type 3), `CIdealCircumstance` (`272` B, Type 5), `CIdealOperationEntry` (`64` B), `IdealNamedFloatEntry` (`16` B), `IdealBucketEntry` (`24` B), plus high-xref AI helpers and 17 `AICallback_*` handlers.

---

## Key Typed Structs in `/RendOGL.dll` (`0` `*Partial` remaining)

- **Core / Renderer / View**: `OGLRenderer` (`19,652` B), `OGLRendererVtable` (`280` B), `OGLRendererGammaTables` (`2,048` B), `OGLRenderBatchCounters` (`32` B), `OGLFactoryInterface` (`200` B), `OGLConsoleVariable` (`40` B; absorbed `OGLCvarValuePartial`), `OGLViewOrientation` (`208` B; `world_and_view_matrices` at `+0x24`), `OGLViewState` (`420` B; `aCull_mins`, `aCull_maxs`, `aProjection_matrix`, `aFrustum_planes`), `OGLInternedNameEntry` (`16` B).
- **BSP, Models & Resources**: `OGLBspModel` (`628` B), `OGLSmmModel` (`376` B), `OGLInlineBrushModel` (`332` B), `OGLBspFogVolume` (`100` B), `OGLBspDiskFog` (`72` B), `OGLBspDiskSubmodel` (`56` B), `OGLBspSubmodel` (`56` B), `OGLBspTextureInfo` (`48` B), `OGLBspDiskTextureInfo50` (`76` B), `OGLBspDiskTextureInfo51` (`104` B), `OGLBspSurfaceLightmap` (`52` B), `OGLBspTraversalNode` (`56` B), `OGLLightmapStyleGeometry` (`36` B), `OGLResourceDiskHeader` (`20` B), `OGLResourceDiskEntry` (`88` B), `OGLResourceEntry` (`96` B), `OGLResourceCacheEntry` (`1,056` B), `OGLResourceFileHandle` (`1,036` B).
- **Textures, Shaders, Combiners & Procedures**: `OGLImage` (`44` B), `OGLTextureInfo` (`228` B; `has_palette_alpha` at `+0xd4`), `OGLTextureSequenceLinks` (`16` B; `compressed_payload_size` at `+0x00`), `OGLTextureLayer` (`32` B; `texture_procedure` at `+0x04`), `OGLTextureLayerTexgen` (`4` B; `env_mode` at `+0x00`), `OGLTextureProcedure` (`132` B), `OGLWaterDrop` (`16` B), `OGLWaterPhongProcedure` (`6,844` B), `OGLGlassProcedure` (`204` B), `OGLSpark` (`8` B), `OGLSparksProcedure` (`1,227` B), `OGLVertexProgram` (`132` B), `OGLPixelShader` (`96` B), `OGLTextureShaderInstruction` (`36` B), `OGLTextureShaderLexerBuffer` (`40` B), `OGLCombinerLexerBuffer` (`40` B), `OGLFinalCombiner` (`64` B; `final_product_used` at `+0x00`).
- **Effectors, Geometry & Queued Rendering**: `OGLEffector` (`304` B), `OGLEffectorLayer` (`56` B), `OGLEffectorHardwarePassEntry` (`60` B; `pixel_shader` at `+0x38`), `OGLEffectorHardwarePassGroup` (`16` B), `OGLEffectorManagerHeader` (`12` B), `OGLEffectorRegistry` (`44` B), `OGLEffectorRegistryArray` (`12` B), `OGLEffectorSurfaceSettings` (`276` B), `OGLLightMaterial` (`208` B), `OGLDynamicLight` (`56` B), `OGLLightFlareElement` (`64` B), `OGLSystemFlare` (`40` B), `OGLSpriteViewOcclusion` (`44` B), `OGLPackedRenderEntry` (`8` B), `OGLRenderElementBase` (`24` B), `OGLProceduralBranch` (`152` B), `OGLQueuedFan2D` (`396` B), `OGLQueuedFan3D` (`460` B), `OGLWorkVertex32` (`32` B), `OGLWinding` (`16` B), `OGLStripMesh` (`100` B), `OGLTexCoordStretch` (`28` B), `OGLTexCoordTurbulence` (`28` B).
- **SMD, Terrain, Patches & Particles**: `OGLModelBase` (`308` B), `OGLSmdModel` (`424` B), `OGLSmdBone` (`624` B), `OGLSmdJoint` (`52` B; `aPosition` at `+0x00`), `OGLSmdAnimationResource` (`308` B), `SmdDiskBone124` (`292` B), `SmdDiskBone144` (`324` B), `SmdEntityWeaponFields` (`948` B), `OGLTerrain` (`4,400` B), `OGLTerrainSector` (`120` B; `prev_lod` at `+0x76`), `OGLTerrainSectorSampleAux` (`16` B), `OGLTerrainSpatialNode` (`48` B), `OGLTerrainCollisionMesh` (`48` B), `OGLPatchCollisionFacet` (`320` B), `OGLPatchCollisionMesh` (`40` B), `OGLPatchGrid` (`199,708` B), `OGLParticleMovementStage` (`28` B), `OGLParticleMotionConfig` (`288` B), `OGLParticle` (`220` B), `OGLParticleSpray` (`708` B), `OGLParticleSprayData` (`684` B).

---

## Suggested Next Steps

1. **Create remaining `CRE*` (`OGLRenderElementBase` subclass) structs in `/RendOGL.dll`**: `CREPolyBlend` (`0x88` = `136` B), `CREAnimPolyBlend` (`0x8c` = `140` B), `CRESkyZone` (`0x50` = `80` B), plus curve-grid render element (`EmitIndexedCurveGridVertices` `20029ec0`), and propagate `OGLRenderer *` / `OGLEffector *` / `OGLBspModel *` / `OGLSmdModel *` across remaining untyped functions.
2. **Fill remaining `unknown_*` / raw fields** in `SmdEntityWeaponFields` (`948` B), `OGLLightMaterial` (`208` B), `OGLSlvBspModelKeyFields` (`564` B), `OGLRenderer` (`19,652` B), and `OGLRendererVtable` (`280` B).
3. **Propagate `CIdealObjective *` / `CIdealCircumstance *`** across the remaining `AICallback_*` handlers (`10092ed0`–`100c5c90`, 56 remaining) in `/ShineEng.dll` and `ConstructIdealObjectType1` / `Type4` / `Type6` / `Type9`.
4. **Propagate `CEntity *` / `CSMovedGeomModelObject *`** into remaining mover/entity handlers (`10066000`–`10075000`) and `ServerAllocateIndexedObjectByType` / `ServerAllocateGenericIndexedObject` callers in `/ShineEng.dll`.
5. **Audit `/Shine.exe`** if needed once `/ShineEng.dll` and `/RendOGL.dll` struct propagation slows down.
