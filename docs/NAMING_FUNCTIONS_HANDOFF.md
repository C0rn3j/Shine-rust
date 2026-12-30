# Historical DLL Function, Class & Field Naming Handoff

## 1. Purpose & Scope

This document collects original author `Class::mfMethod` / `AIF_OBJ_*` names, assertion expressions exposing member/field names, and historical source-file paths extracted from older and newer Shine engine builds on disk that were stripped from the Nov 16, 2001 target binaries (`../Bin/ShineEng.dll`, `../Bin/RendOGL.dll`, `../Bin/RendD3D8.dll`).

### What these DLLs do **not** provide
- **No debug info or PDBs:** All 9 DLLs under `../Shine-DLLs/` (and both `../Bin/*_original_CZ_disc.dll` builds) have `dbg_sz = 0`.
- **No breakthroughs for the 11 remaining unmatched `ShineEng` functions** listed in [SHINEENG-DECOMP-HANDOFF.md](SHINEENG-DECOMP-HANDOFF.md):
  - `../Shine-DLLs/2001-12-06/ShineEng.dll` is **code-identical** to `../Bin/ShineEng.dll` across all 11 functions (9 have 0 masked code diffs; `UpdateBotMovementAndAimControls` and `StepBotNavigationPath` differ solely by `22` and `66` `__LINE__` immediates shifted by `+11` in `Ideal_AI_World.cpp`).
  - `../Shine-DLLs/2000-07-10/*` are byte-for-byte identical to `../htttest/Bin/*` (already analyzed in [SHINEENG-DECOMP-HANDOFF.md](SHINEENG-DECOMP-HANDOFF.md)).
  - `../Shine-DLLs/1999-12-09/ShineEng.dll` predates the bot AI procedures (`AIF_OBJ_*`, `mfKnockOnKeys`, `mfCheckTrace`, `mfBuildTrace*`), `FragHit`/`RedCaptureHit`/`BlueCaptureHit`/`DomPoints`, and `info_player_intermission`.

### Concurrent-work boundaries
Sections below are separated by target DLL (`ShineEng.dll`, `RendOGL.dll`, `RendD3D.dll`/`RendD3D8.dll`). When applying names, only touch the target DLL you own — never modify `RendOGL` sources, configs, `progress/RendOGL*.csv`, or Ghidra `/RendOGL.dll` while working on `ShineEng` (and vice versa).

---

## 2. Inventory of Historical Reference DLLs

| Build | File | Size (B) | Timestamp (UTC) | Compiler (Rich) | SHA-256 (prefix) | Notes |
|---|---|---:|---|---|---|---|
| 1999-12-09 | `../Shine-DLLs/1999-12-09/ShineEng.dll` | 659,456 | `0x384fd980` | VC6 RTM (`8168`) | `c5b6c42c...` | Newest *earliest* build; `D:\MyProj\Engine3D\Shine\mygame\...` |
| 1999-12-09 | `../Shine-DLLs/1999-12-09/RendOGL.dll` | 380,928 | `0x384fc8ae` | VC6 RTM (`8168`) | `bf3942d5...` | `3` assert sites, `27` extra guard names vs target |
| 1999-12-09 | `../Shine-DLLs/1999-12-09/RendD3D.dll` | 421,888 | `0x384fd97d` | VC6 RTM (`8168`) | `10707414...` | D3D7 era; `31` assert sites, `35` extra guard names vs `RendD3D8` |
| 2000-07-10 | `../Shine-DLLs/2000-07-10/ShineEng.dll` | 1,380,352 | `0x3969c03c` | VC6 RTM (`8168`) | `8e0263f0...` | **Byte-identical** to `../htttest/Bin/ShineEng.dll` |
| 2000-07-10 | `../Shine-DLLs/2000-07-10/RendOGL.dll` | 540,672 | `0x39698e0d` | VC6 RTM (`8168`) | `e4e6b385...` | **Byte-identical** to `../htttest/Bin/RendOGL.dll` |
| 2000-07-10 | `../Shine-DLLs/2000-07-10/RendD3D.dll` | 581,632 | `0x3969a9c7` | VC6 RTM (`8168`) | `ea459bfe...` | **Byte-identical** to `../htttest/Bin/RendD3D.dll` |
| 2001-03 (CZ) | `../Bin/ShineEng_original_CZ_disc.dll` | 1,794,048 | `0x3aa4d76c` | VC6 SP4 (`8799`) | `0db15e81...` | Retail CZ disc; `D:\MyProj\Engine3D\Shine\MyGame\...` |
| 2001-03 (CZ) | `../Bin/RendOGL_original_CZ_disc.dll` | 696,320 | — | VC6 SP4 (`8799`) | `b892ba7a...` | Retail CZ disc OpenGL renderer |
| **2001-11-16 (Target)** | `../Bin/ShineEng.dll` | 1,843,200 | `0x3bf538f0` | VC6 SP4 (`8799`) | `0af5bdf6...` | `F:\prejects\shine2\...` |
| **2001-11-16 (Target)** | `../Bin/RendOGL.dll` | 868,352 | — | VC6 SP4 (`8799`) | `24aea8b7...` | `F:\prejects\shine2\...` |
| **2001-11-16 (Target)** | `../Bin/RendD3D8.dll` | 770,048 | — | VC6 SP4 (`8799`) | `61ea2d2a...` | `F:\prejects\shine2\...` |
| 2001-12-06 | `../Shine-DLLs/2001-12-06/ShineEng.dll` | 1,847,296 | `0x3c0f5d68` | VC6 SP4 (`8799`) | `6ce911fb...` | Adds `EffectorEditor.dll` & lighting-compiler strings; `0` extra asserts |
| 2001-12-06 | `../Shine-DLLs/2001-12-06/RendOGL.dll` | 868,352 | `0x3c0f5c13` | VC6 SP4 (`8799`) | `0f29abbc...` | `0` extra asserts or guard names vs target |
| 2001-12-06 | `../Shine-DLLs/2001-12-06/RendD3D8.dll` | 770,048 | `0x3c0f5c6a` | VC6 SP4 (`8799`) | `65b39e34...` | `0` extra asserts or guard names vs target |

> **`.rdata` string-boundary pitfall:** In VC6-linked DLLs, several guard strings immediately follow IEEE-754 float/double constants with **no separating NUL byte**, so naive `strings` output merges the high byte of the constant onto the front of the class name. Always confirm the true start VA from `.text` xrefs:
> - `1999-12-09/ShineEng.dll`: `CMaterial::mfForName` after `256.0f` (`0x43800000`, looks like `CCMaterial::mfForName`); `CServerPhysic::mfPhysics` after `1.25f` (`0x3fa00000`, looks like `?CServerPhysic::mfPhysics`); `CScreen::mfUpdate` after `double 320.0` (`0x4074000000000000`, looks like `t@CScreen::mfUpdate`); `CClientParse::mfParseServerInfo` after `85.0f` (`0x42aa0000`, looks like `BCClientParse::mfParseServerInfo`).
> - `2000-07-10/ShineEng.dll`: `CServer::mfInitRules` after `0.9f` (`0x3f666666`, looks like `fff?CServer::mfInitRules`); `CClientGame::mfCalcView` after `0x3bb40168` (`0.00549333...`, looks like `;CClientGame::mfCalcView`); `CWorld::mfSetWorld` after `97.0f` (`0x42c20000`, looks like `BCWorld::mfSetWorld`); `CReferenceMapPoint::mfFillTracePoints` after `35.2f` (`0x420ccccd`, looks like `BCReferenceMapPoint::mfFillTracePoints`).
> - `2000-07-10/RendD3D.dll`: `CCurvWorld::mfCreatePatchFacets` IS genuinely `CCurvWorld` (two `C`s, confirmed by `.text` xref at `0x20024609`), preceded by float `8.0f` (`0x41000000`). Other float-prefixed strings in `RendD3D.dll` include `CTess::mfTessCurve` (after `0.1f`), `CRender3D::mfOccludeObjects` (after `8.225806f`), `CEffector::mfClearAll` (after `32768.0f`), `CRender3DD3D::mfRB_End` (after `16383.0f`), `CRender3DD3D::mfDestroyWindow` (after `1306601344.0f`), `CRModelMotion::mfLoadDefaultEffector` (after `120.0f`), `TMap::TMap` (after `6.1035e-5f`).

---

## 3. `ShineEng.dll` Original Function & Class Naming Leads

Cross-checking `progress/ShineEng.csv` (`6,894` names) showed virtually none of these exact original `Class::mfMethod` names are applied yet (only `CClientParse_mfParseServerMessage` overlaps `CClient::mfParseServerMessage`).

### 3.1 `1999-12-09/ShineEng.dll` (30 stripped symbols)

| Original Symbol | Historical `.text` Xref VA(s) | Diagnostic String / Context |
|---|---|---|
| `CMaterial::mfForName` | `0x1000cb0f` | Float `256.0f` immediately precedes string |
| `CClient::mfFreeLocalObj` | `0x10006745` | `"CClient::mfFreeLocalObj: not active"` |
| `CClient::mfFreeSpriteObj` | `0x10007165` | `"CClient::mfFreeSpriteObj: not active"` |
| `CClient::mfParseServerMessage` | `0x1000a08a` | `"CClient::mfParseServerMessage: Bad server message\n"` |
| `CClient::mfRelinkObjects` | `0x10005148` | Guard string |
| `CClient::mfSignonReply` | `0x1000541d` | `"CClient::mfSignonReply: %i\n"` |
| `CClientParse::mfObjectNum` | `0x100086d1` | `"CClientParse::mfObjectNum: %i is an invalid number"` |
| `CClientParse::mfParseClientdata` | `0x1000992e` | Guard string |
| `CClientParse::mfParseLightStyle` | `0x10009aaa` | `"CClientParse::mfParseLightStyle: bad lightstyle string length"` (moved to `CClientGame::mfParseLightStyle` in 2000) |
| `CClientParse::mfParseServerInfo` | `0x10008aa5` | Float `85.0f` immediately precedes string |
| `CClientWorld::mfAreaObjects` | `0x1000ab3b` | `"CClientWorld::mfAreaObjects: MAXCOUNT"` |
| `CIdealObject::mfTestParent` | `0x10049a36` / `0x100499ea` | `"CIdealObject::mfTestParent: \n The parent of the object %s has not the name"` / `"object without the name"` |
| `CIdeal_AI_World::mfCreateObject` | `0x100450d1` | Guard string |
| `CMenu::mfPrintfAt` | `0x100110f0` | Guard string |
| `CNetDriverLoop::mfSendMessage` | `0x10003a86` | `"CNetDriverLoop::mfSendMessage: overflow\n"` |
| `CNetLanWINSOCK::mfGetAddrFromName` | `0x1006485d` | `"CNetLanWINSOCK::mfGetAddrFromName: couldn't resolve \"%s\"\n"` |
| `CRealShineApp::mfScreenShot_f` | `0x1006e9aa` | `"CRealShineApp::mfScreenShot_f: Couldn't create a TGA"` |
| `CScreen::mfUpdate` | `0x10016eff` | Double `320.0` immediately precedes string |
| `CServer::mfSendModel` | `0x1002163b` | Guard string |
| `CServer::mfSendModels` | `0x100216ff` | Guard string |
| `CServer::mfSendServerInfo` | `0x1001fd94` | Guard string |
| `CServer::mfWriteClientdataToMessage` | `0x10021c84` | Guard string |
| `CServer::mfWriteObjectsToClient` | `0x10021078` | Guard string |
| `CServerPhysic::mfFlyMove` | `0x10019d90` | `"CServerPhysic::mfFlyMove: !trace.obj"` |
| `CServerPhysic::mfPhysics` | *(no direct `.text` xref)* | `.rdata`-only string after float `1.25f` |
| `CServerPhysic::mfPhysics_Client` | `0x1001bcec` | `"CServerPhysic::mfPhysics_Client: bad movetype %i"` |
| `CServerWorld::mfFloodArea_r` | `0x100246a3` | `"CServerWorld::mfFloodArea_r: reflooded"` |
| `CSound::mfInit` | `0x100172c4` | Guard string |
| `CView::mfCalcRefdef` | `0x100190a4` | Guard string |
| `CView::mfRenderView` | `0x10019459` | Guard string |

*(Note: `1999-12-09/ShineEng.dll` also has `CClientParse::mfParseServerMessage` format strings at `0x1000a3b3`, `0x1000a4bb`, `0x1000a522`, `0x1000a624`, `0x1000a6b5` — already present in target.)*

### 3.2 `2000-07-10/ShineEng.dll` (= `../htttest/Bin/ShineEng.dll`)

#### Engine / Game / World / Rules
| Original Symbol | Historical `.text` Xref VA(s) | Notes |
|---|---|---|
| `CServer::mfInitRules` | `0x10044934` | Float `0.9f` precedes string |
| `CClientGame::mfCalcView` | `0x1001384f` | Float `0x3bb40168` precedes string |
| `CClientGame::mfParseLightStyle` | `0x100089fa` | `"CClientGame::mfParseLightStyle: bad lightstyle string length"` |
| `CWorld::mfSetWorld` | `0x100dac20` | Float `97.0f` precedes string |
| `CRuleProfile::mfCompileMapDesc` | `0x10045c99` | Guard string |
| `CReferenceMapPoint::mfFillTracePoints` | `0x100b5d53` | Float `35.2f` precedes string (`0x100b5cb1` refs the float) |
| `mfCreateObjectRefPoints` | `0x100b14b5` | `"Ref_Map.mfCreateObjectRefPoints... \n"` |

#### Containers
| Original Symbol | Historical `.text` Xref VA(s) |
|---|---|
| `CBArray::Add` | `0x100468e4` |
| `CBArray::Empty` | `0x10046590` |
| `CBArray::~CBArray` | `0x1004639d` |
| `TUArray::Add` | `0x100467b3` |
| `TUArray::AddItem` | `0x10046626` |
| `TUArray::Empty` | `0x100464ed` |
| `TUArray::operator()` | `0x1004672c` |

#### Ideal AI Core (25 methods)
| Original Symbol | Historical `.text` Xref VA(s) | Notes |
|---|---|---|
| `CIdealObject::mfAddObjectInCache` | *(no direct `.text` xref)* | `.rdata`-only |
| `CIdealObject::mfFindObject` | `0x100a951e` | |
| `CIdealObject::mfGetCircumstance` | `0x100a96de` | |
| `CIdealObject::mfGetCircumstances` | `0x100a979f` | |
| `CIdealObject::mfGetSentence` | `0x100a9824` | |
| `CIdealObject::mfTestParent` | `0x100a8cfa` | `"CIdealObject::mfTestParent: \n The parent of the object %s has not the name"` |
| `CIdeal_AI_World::mfCheckObjectives` | `0x1009a4a2` | |
| `CIdeal_AI_World::mfCheckOperation` | `0x100a4b12` | |
| `CIdeal_AI_World::mfCheckSubjectsOfSentences` | `0x100a34a2` | |
| `CIdeal_AI_World::mfClearKnockings` | *(no direct `.text` xref)* | `.rdata`-only |
| `CIdeal_AI_World::mfCollectCurrentThinkObjects` | *(no direct `.text` xref)* | `.rdata`-only |
| `CIdeal_AI_World::mfCollectEvents` | `0x1009782b` | |
| `CIdeal_AI_World::mfCreateObject` | `0x10095f4c` | |
| `CIdeal_AI_World::mfCreateObjective` | `0x1009acfe` | |
| `CIdeal_AI_World::mfCreateProcedure` | `0x1009af31` | |
| `CIdeal_AI_World::mfEvaluationOfSentences` | `0x10098260` | |
| `CIdeal_AI_World::mfExecuteSentences` | `0x10098577` | |
| `CIdeal_AI_World::mfInsertInThinkLink` | *(no direct `.text` xref)* | `.rdata`-only |
| `CIdeal_AI_World::mfResetOperations` | *(no direct `.text` xref)* | `.rdata`-only |
| `CIdeal_AI_World::mfRunCurrentThinkObjects` | `0x100986dc` | |
| `CIdeal_AI_World::mfSelectBestSentences` | *(no direct `.text` xref)* | `.rdata`-only |
| `CIdeal_AI_World::mfSpawnIdealObjectsFromDictionary` | `0x10095e8d` | |
| `CIdeal_Circumstance_Object::mfCalc` | `0x100a584e` | |
| `CIdeal_Circumstance_Object::mfCalcCircumstance` | `0x100a55e8` | |
| `CIdeal_Instruction_Object::mfProcessingEvent` | `0x100a61ab` | |

#### Bot AI Procedures (`AIF_OBJ_*`)
| Original Symbol | Historical `.text` Xref VA(s) | Notes |
|---|---|---|
| `AIF_OBJ_FightingDuel_Check` | `0x1008eed5` | Also in `CZ_disc` (`0x100c0447`) |
| `AIF_OBJ_FightingDuel_GetTargetsFild` | `0x1008f39b` | Also in `CZ_disc` (`0x100c099a`) |
| `AIF_OBJ_FightingPros_GetTargetsFild` | `0x1008eadd` | Also in `CZ_disc` (`0x100bf71a`) |
| `AIF_OBJ_GoKuda_Nito_Autorun` | `0x1008f465` | Also in `CZ_disc` (`0x100c0a91`) |
| `AIF_OBJ_LowFighting_CheckChild` | *(no direct `.text` xref)* | `.rdata`-only; also in `CZ_disc` |
| `AIF_OBJ_WeaponControl_Think` | `0x1008d96d` | |

### 3.3 `../Bin/ShineEng_original_CZ_disc.dll` (March 2001)

Extra Domination bot AI names stripped before Nov 2001 (in addition to retaining the `AIF_OBJ_FightingDuel_*`, `AIF_OBJ_FightingPros_GetTargetsFild`, `AIF_OBJ_GoKuda_Nito_Autorun`, `AIF_OBJ_LowFighting_CheckChild`, and `CClientGame::mfParseLightStyle` entries above, where `CClientGame::mfParseLightStyle` is at `0x1000b1ed`):

| Original Symbol | Historical `.text` Xref VA(s) | Notes |
|---|---|---|
| `AIF_OBJ_DOM_CHECK_POINT_Check` | `0x1009e30f` | |
| `AIF_OBJ_DOM_Commander_Check` | `0x1009ca48` | |
| `AIF_OBJ_DOM_FREE_WALKER_Check` | *(no direct `.text` xref)* | `.rdata`-only |
| `AIF_OBJ_DOM_Main_Think` | `0x1009c706` | |
| `AIF_OBJ_DOM_POINTS_DEFENDER_Check` | *(no direct `.text` xref)* | `.rdata`-only |

### 3.4 `../Shine-DLLs/2001-12-06/ShineEng.dll` (Dec 6, 2001)

| Original Symbol | Historical `.text` Xref VA(s) | Notes |
|---|---|---|
| `CIdeal_Procedure_Object::mfRunProcedure` | `0x100eb816`, `0x100eb864` | Guard string |
| `mfStartEffectorEditor_f` | `0x1014499c` | Added with EffectorEditor/lightmap-compiler strings: `EffectorEditor.dll`, `e_Reload`, `e_Start`, `e_Stop`, `efStart`, `efStop`, `VISFast`, `VISMerge`, `VISNoPassage`, `VISNoSort`, `VISTestLevel`, `VISVerbose`, `BSPVerbose`, `LMResolution`, `FogTess`, `NoFlareLights`, `NoTJunctions`, `NoTrace`, `NoWater`, `ScaleAreaLight`, `ScalePointLight`, `ScaleRadiusLight`, `StylesMin`, `Ambient`, `AngleMask`, `angle_power`/`anglepower`, `focus`, `light_geom`/`lightgeom`, `light_parallel`/`lightparallel`, `light_spot`/`lightspot`, `MaskFN1`, `MaskFN2`, `NBeams`, `Extra`, `Extrawide`, `aviplay magnus.avi full` |

---

## 4. `ShineEng.dll` Field, Struct & Source-File Naming Leads (Extra Assertions)

| Source File | Line(s) | Assertion Expression | Build(s) | Recovered Identifier / Field Names |
|---|---:|---|---|---|
| `CGPackets.cpp` | 313 | `mLatestSnapshotNum < mS.mProcessedSnapshotNum + 1000` | `2000-07-10` | `mLatestSnapshotNum`, `mS.mProcessedSnapshotNum` |
| `CGPackets.cpp` | 381 | `n >= mLatestSnapshotNum` | `2000-07-10` | `mLatestSnapshotNum` |
| `CGPackets.cpp` | 423 | `mNextSnap->serverTime >= mSnap->serverTime` | `2000-07-10` | `mNextSnap->serverTime`, `mSnap->serverTime` |
| `Client.cpp` | 177 | `mClParse.mLastPacket.serverTime >= mSnapOldFrameServerTime` | `2000-07-10` | `mClParse.mLastPacket.serverTime`, `mSnapOldFrameServerTime` |
| `ClientObj.cpp` *(later split into `CGMarks.cpp`)* | 382, 554 | `radius > 0` | `1999-12-09` | `radius` |
| `ClientObj.cpp` *(later split into `CGMarks.cpp`)* | 383 | `Mark != 0` | `1999-12-09` | `Mark` |
| `MathLib.cpp` | 695 | `sides != 0` | `2000-07-10` | `sides` |
| `TCommon.h` | 621–623, 729–730, 736–738 | `Count>=0`, `ArrayNum>=0`, `ArrayMax>=ArrayNum`, `i>=0`, `i<=ArrayNum` | `2000-07-10` | `Count`, `ArrayNum`, `ArrayMax` |
| `DirectSound.cpp` *(renamed `DirectSound3D.cpp` by 2001)* | 415–421 (1999), 818–824 (2000) | `pbWrite1 != NULL`, `cbLen1 == it->mSize`, `0 == cbLen2`, `NULL == pbWrite2` | `1999-12-09`, `2000-07-10` | `pbWrite1`, `cbLen1`, `it->mSize`, `cbLen2`, `pbWrite2` |
| `DirectSound.cpp` | 575–1042 (1999), 963–1430 (2000) | `m_lpDirectSound`, `m_lpDirectSoundBuffer`, `m_lpDirectSound3DBuffer`, `m_lpDirectSound3DListener` | `1999-12-09`, `2000-07-10` | `m_lpDirectSound`, `m_lpDirectSoundBuffer`, `m_lpDirectSound3DBuffer`, `m_lpDirectSound3DListener` |

**Source-path evolution across builds:**
- Root path: `D:\MyProj\Engine3D\Shine\mygame\...` (1999-12-09) -> `D:\MyProj\Engine3D\Shine\MyGame\...` (2000-07-10 & 2001-03 CZ) -> `F:\prejects\shine2\...` (2001-11-16 target & 2001-12-06).
- `Shared\Basic\Names.cpp` -> `Shared\Names.cpp` in `2001-12-06` across all three DLLs (`ShineEng.dll`, `RendOGL.dll`, `RendD3D8.dll`).

---

## 5. `RendOGL.dll` & `RendD3D.dll` / `RendD3D8.dll` Naming Leads

Cross-checking `progress/RendOGL.csv` (`2,327` names) showed virtually none of these exact `Class::mfMethod` names are applied yet (only `LogGlReadPixels` partially overlaps `CRender3DOpenGL::ReadPixels`).

### 5.1 `RendOGL.dll` stripped symbols (deduplicated across `1999-12-09`, `2000-07-10`, `2001-03 CZ_disc`)

#### `CEffector`
| Original Symbol | `1999-12-09` Xref | `2000-07-10` Xref | `2001-03 CZ_disc` Xref |
|---|---|---|---|
| `CEffector::mfClEfCompileAnimPolyBlend` | `0x1001d863` | `0x2002d09f` | `0x20034c8b` |
| `CEffector::mfClEfCompileCollideParticleSpray` | `0x1001dd69` | `0x2002d6b9` | `0x200352a9` |
| `CEffector::mfClEfCompileFlareProp` | — | `0x2002cb2a` | `0x2003422a` |
| `CEffector::mfClEfCompileMoveParticleSpray` | `0x1001db66` | `0x2002d4bf` | `0x200350af` |
| `CEffector::mfClEfCompileMoveTypeSqueeze` | — | `0x2002d2e0` | `0x20034ed0` |
| `CEffector::mfClEfCompileMoveTypeWave` | `0x1001d930` | `0x2002d180` | `0x20034d70` |
| `CEffector::mfClEfCompileMoveTypeWhirl` | — | `0x2002d230` | `0x20034e20` |
| `CEffector::mfClEfCompileMoveTypeWhirlVertical` | `0x1001d9e0` | — | — |
| `CEffector::mfClEfCompileParticleInfo` | `0x1001e0a6` | `0x2002da15` | `0x20035605` |
| `CEffector::mfClEfCompileParticleSpray` | `0x1001e31c` | `0x2002dcac` | `0x200358b3` |
| `CEffector::mfClEfCompilePolyBlend` | `0x1001d742` | `0x2002cdf6` | `0x200349d2` |
| `CEffector::mfClEfCompileTree` | — | — | `0x200346d0` |
| `CEffector::mfCompileLight` | `0x10019ec8` | — | — |
| `CEffector::mfCompileTexModulate` | `0x1001b1a3` | `0x2002991d` | — |
| `CEffector::mfFindInScript` | `0x100191a3` | `0x20027133` | — |

#### `CModel` / `CModelBsp`
| Original Symbol | `1999-12-09` Xref | `2000-07-10` Xref | Diagnostic String |
|---|---|---|---|
| `CModel::mfLoadEdges` | `0x100067b7` | — | `"CModel::mfLoadEdges: funny data size in resource <%s>"` |
| `CModelBsp::mfCalcNormals` | `0x1000938d` | `0x2000f355` | Guard string |
| `CModelBsp::mfLoadAreaPortals` | `0x10008227` | — | `"CModelBsp::mfLoadAreaPortals: funny data size in resource <%s>"` |
| `CModelBsp::mfLoadAreas` | `0x10008127` | — | `"CModelBsp::mfLoadAreas: funny data size in resource <%s>"` |
| `CModelBsp::mfLoadFogBrushes` | `0x10006b90` | — | `"CModelBsp::mfLoadFogBrushes: fog brush sideNumber out of range (%d) in resource <%s>"` |
| `CModelBsp::mfLoadSurfedges` | `0x100068b7` | — | `"CModelBsp::mfLoadSurfedges: funny data size in resource <%s>"` |
| `CModelBsp::mfLoadVertexes` | `0x100066af` | — | `"CModelBsp::mfLoadVertexes: funny data size in resource <%s>"` |
| `CModelBsp::mfTessWorld` | `0x10008b08` | — | Guard string |

#### `CLight` / `CTess` / `CREPolyMesh` / `CRender3D` / `CRender3DOpenGL`
| Original Symbol | `1999-12-09` Xref | `2000-07-10` Xref | `2001-03 CZ_disc` Xref | Diagnostic String |
|---|---|---|---|---|
| `CLight::mfAllocBlock` | `0x100220f7` | — | — | `"Consecutive alloc to CLight::mfAllocBlock(%d, %d) failed"` |
| `CLight::mfBuildLightMap` | `0x1002d3fe` | — | — | `"CLight::mfBuildLightMap called for non-lit surface"` |
| `CTess::mfPutPolygonInPool` | `0x10027076`, `0x10028bd6` | — | — | `"CTess::mfPutPolygonInPool: mtNumEmittedTris > MAX_SUBDIVIDED_TRIS"` |
| `CTess::mfSurfaceFaceFromTriPool` | `0x1002761a` | — | — | `"CTess::mfSurfaceFaceFromTriPool: unknown 'method'\n"` |
| `CREPolyMesh::mfFillRB` | — | — | `0x200279b9` | `"CREPolyMesh::mfFillRB: indices > MAX_INDICES (%d > %d)\n"` |
| `CRender3D::mfRB_CheckOverflow` | `0x10025806` | `0x2002164b`, `0x20035b96` | `0x20056bc9` | `"CRender3D::mfRB_CheckOverflow: indices > MAX (%d > %d)\n"` |
| `CRender3DOpenGL::ReadPixels` | `0x1002b513` | — | — | Guard string |
| `CRender3DOpenGL::mfFinishDraw` | `0x1002b26c` | — | — | `"CRender3DOpenGL::mfFinishDraw - SwapBuffers failed"` |
| `CRender3DOpenGL::mfDrawPartialEf` | — | `0x2003b599` | `0x20044725` | Guard string |
| `CRender3DOpenGL::mfRB_DrawAll` | `0x10030da6` | `0x20040e57` | — | Guard string |

**Extra `RendOGL` assertion fields (vs `../Bin/RendOGL.dll`):**
- `GLSystem.cpp:771` (`1999-12-09`) / `802` (`2000-07-10`): `mGLC.mhLibHandleGDI`
- `MathLib.cpp:695` (`2000-07-10`): `sides != 0`

### 5.2 `RendD3D.dll` (`1999-12-09`, `2000-07-10`) & `RendD3D8.dll` (`2001-12-06`)

D3D-specific and shared-renderer/container methods not present in `../Bin/RendD3D8.dll` *(in addition to the shared `CEffector`, `CModel`, `CModelBsp`, `CLight`, `CTess`, and `CRender3D::mfRB_CheckOverflow` symbols already listed in §5.1)*:

| Original Symbol | `1999-12-09` Xref | `2000-07-10` Xref | Notes / Diagnostic String |
|---|---|---|---|
| `CLightD3D::mfAllocBlock` | `0x1092af86` | — | `"Consecutive calls to CLightD3D::mfAllocBlock(%d,%d) failed (dynamic)"` |
| `CLightD3D::mfBuildLightMap` | `0x1092a4de` | — | `"CLightD3D::mfBuildLightMap called for non-lit surface"` |
| `CRender3DD3D::RecognizePixelFormat` | `0x1092f821` | `0x2003ec11` | |
| `CRender3DD3D::mfBlendScreen` | `0x1093f1cf` | — | |
| `CRender3DD3D::mfDestroyWindow` | *(no direct `.text` xref)* | *(no direct `.text` xref)* | `.rdata`-only (after float `1306601344.0f`) |
| `CRender3DD3D::mfDrawEf` | — | `0x20050bf6` | |
| `CRender3DD3D::mfDrawPartialEf` | — | `0x20050f66` | |
| `CRender3DD3D::mfMTCmdsDrawMesh` | `0x1092d2fc` | `0x2003c22b` | `"DrawIndexedPrimitiveStrided error"` |
| `CRender3DD3D::mfMTDrawMesh` | — | `0x2003c4dd` | `"DrawIndexedPrimitiveStrided error"` |
| `CRender3DD3D::mfMTDrawMeshBump` | — | `0x2003c5c5`, `0x2003c694` | `"DrawIndexedPrimitiveStrided error"` |
| `CRender3DD3D::mfRB_DrawAll` | `0x1092e105` | `0x2003d4eb` | |
| `CRender3DD3D::mfRB_DynLM` | — | `0x2003c9de` | `"DrawIndexedPrimitiveStrided error"` |
| `CRender3DD3D::mfRB_End` | — | *(no direct `.text` xref)* | `.rdata`-only (after float `16383.0f`) |
| `CRender3DD3D::mfRegisterVariables` | — | `0x2004e800` | |
| `CRender3DD3D::mfRenderAnimEffector` | — | `0x2003bf5d` | `"DrawIndexedPrimitiveStrided error"` |
| `CRender3DD3D::mfRenderCmdsEffector` | `0x1092cd01` | `0x2003b93e` | `"CRender3DD3D::mfRenderCmdsEffector error"` |
| `CRender3DD3D::mfRenderEffector` | — | `0x2003bd0d` | `"DrawIndexedPrimitiveStrided error"` |
| `CRender3DD3D::mfRenderPortalEffector` | — | `0x2003ba00` | `"DrawIndexedPrimitiveStrided error"` |
| `CRender3DD3D::mfShowLines` | — | `0x2003c014`, `0x2003c066` | `"DrawIndexedPrimitiveStrided error"` |
| `CRender3D::mfOccludeObjects` | — | `0x200320cb` *(float)* | String after float `8.225806f` |
| `CEffector::mfClearAll` | — | *(no direct `.text` xref)* | `.rdata`-only (after float `32768.0f`) |
| `CMAnimation::mfCompileScript` | — | `0x20010c80` | |
| `CCurvWorld::mfCreatePatchFacets` | — | `0x20024609` | Confirmed `CCurvWorld` (two `C`s), after float `8.0f` |
| `CRModelMotion::mfLoadDefaultEffector` | — | *(no direct `.text` xref)* | `.rdata`-only (after float `120.0f`) |
| `CModelBsp::~CModelBsp()` | — | `0x2000b614` | |
| `CTess::mfTessCurve` | — | `0x2003897d` | After float `0.1f` |
| `STexFiller8888_8888::UploadMipmap` | — | `0x2004aa3e` | |
| `SVertexBuffer::Init` | `0x109367b6` | `0x20045b76` | |
| `SVertexBuffer::Exit` | `0x109368aa` | `0x20045c6a` | |
| `TMap::TMap` | — | `0x20051913` | After float `6.103515625e-05f` |
| `TMap::Empty` | `0x10935e08` | `0x200451c8` | |
| `TMap::~TMap` | `0x10941b26` | `0x20051a16` | |
| `TUArray::Remove` | `0x1094203e` | `0x20051f2e` | |
| `TUArray::operator()` | — | `0x2002e5c7` | |
| `CBArray::~CBArray` | — | `0x2002653d` | |

**Extra D3D assertion fields (from `1999-12-09/RendD3D.dll`, `2000-07-10/RendD3D.dll`, and `2001-12-06/RendD3D8.dll`):**
- `D3DSystem.cpp`: line `432` (1999) / `453` (2000) -> `Desc`
- `D3DTextures.cpp`: lines `327/343/355` (1999) / `353/368/380` (2000) -> `dst`; `443–444, 462–463` (1999) / `465–466` (2000) -> `bind>=0`, `bind<=gNumTextures`; `1586–1587` (1999) / `1658–1659` (2000) -> `Pool->USize<=256`, `Pool->VSize<=256`; `2217` (1999) / `2307` (2000) -> `Pool`; `2264` (1999) / `2356` (2000) -> `ti`
- `DriverD3D.h` (`2000-07-10`): lines `257`, `263` -> `VertexBuffer7`, `Verts7` (`!FAILED(VertexBuffer7->Lock(DDLOCK_NOOVERWRITE,(void**)&Verts7,NULL))`, `DDLOCK_DISCARDCONTENTS`)
- `D3DRETerrain.cpp` (`2001-12-06/RendD3D8.dll`, also in `../Bin/RendD3D8.dll`): lines `233` (`hr == D3D_OK && pl->mpVB`), `245` (`mFreeSlots->PrevLink==&mFreeSlots`), `277`, `285`, `362`, `936`, `941`, `943` (`hr == D3D_OK`)

---

## 6. How to Apply These Leads Safely

1. **Disassemble at the historical xref VA** to confirm the function's behavior, callers, constants, and surrounding strings:
   ```sh
   objdump -d -M intel --start-address=<va-0x80> --stop-address=<va+0x120> <historical_dll>
   ```
2. **Locate the matching function in the Nov 2001 target DLL** (`../Bin/ShineEng.dll`, `../Bin/RendOGL.dll`, or `../Bin/RendD3D8.dll`) via matching error strings, call-graph neighborhood, vtable slot, or instruction signature.
3. **Check for refactors or removals before renaming:**
   - Some methods moved classes (e.g., `CClientParse::mfParseLightStyle` -> `CClientGame::mfParseLightStyle`).
   - Some files were renamed or split (e.g., `ClientObj.cpp` -> `CGMarks.cpp`; `DirectSound.cpp` -> `DirectSound3D.cpp`; `Shared\Basic\Names.cpp` -> `Shared\Names.cpp` in `2001-12-06`).
   - Some `AIF_OBJ_*` procedures (e.g., `AIF_OBJ_FightingDuel_*`, `AIF_OBJ_DOM_*`) may have been removed or replaced by Nov 2001.
   - Never force-apply a historical name without confirming behavioral equivalence in the target binary.
4. **Respect concurrent-work boundaries and keep metadata in sync:** Never touch `RendOGL` files/configs/Ghidra when working on `ShineEng` (and vice versa). When renaming in `decomp/`, keep `config/*_symbols.json`, `progress/*.csv`, and Ghidra synchronized.
