# `RendD3D8.dll` vs `RendOGL.dll` Differences

Both DLLs are built from the same `shine2\RenderDll` codebase and share nearly
identical effector, procedure, and scene logic. Below are the verified
D3D8-specific subsystems and behavioral differences.

### Shared renderer code

The [D3D8 decompilation](../decomp/README.md#shared-renderer-functions) reuses
RendOGL code for resource files, image decoding, procedural textures, model
animation, BSP loading, terrain and patch collision. Addresses can move even
within a shared group: `RotateVectorAroundAxis` starts at `0x20001a80` in
both DLLs, but D3D8 places `AnglesToDirectionVectors` immediately after it.
This shifts `ClassifyBoundsAgainstPlane` from `0x20001f40` to `0x20002030`.

Matching instructions can hide different string operands. D3D8 `0x200675c0`
references `CRender3DD3D::mfUnRegisterVariables` where RendOGL's
`VisitRendererConfigurationWithEngineCallbacks` uses `CRender3DOpenGL::mfUnRegisterVariables`.
Likewise, D3D8 `0x2004d770` uses `CEffector::mfCompileHW` where RendOGL's
`ParseHardwareEffectorSection` uses `CEffector::mfCompile`. Both D3D8 matches
preserve the original exception labels. The parser shares the four-keyword
table and cleanup logic; the unregister wrapper calls `RegisterD3D8Cvars`
(`0x200673d0`) with the engine's unregister callback installed.

## 1. Bump Mapping (EMBM vs DOT3)
See [BUMP_MAPPING.md](BUMP_MAPPING.md) for full details:
- `RendD3D8.dll` implements **EMBM** (`D3DTOP_BUMPENVMAP` + `BumpU8V8`/`BumpU5V5L6`)
  and has an inverted cubemap-creation check that breaks its DOT3 path.
- `RendOGL.dll` implements **DOT3** via `GL_NV_register_combiners` + `GL_EXT_texture_cube_map`
  and never enables EMBM.

## 2. Programmable Shaders (`ps.1.0` / `vs.1.0` vs NV Extensions)
`RendD3D8.dll` compiles Direct3D 8 shader assembly scripts instead of NVIDIA OpenGL extensions:

| Function | VA | Original | Behavior |
|---|---|---|---|
| `CompileD3DPixelShader` | `0x2004f050` | `CPShader_D3D::mfCompile` | Requires `"ps.1.0"` substring; copies script to `+0x50`. Dispatches constant blocks to `ParseD3DPixelShaderParams`. |
| `ParseD3DPixelShaderParams` | `0x2004ee50` | `CPShader_D3D` helper | Parses `Reg` + 4 components into `0x14`-byte entries at `+0x58` (mode 0) or `+0x64` (mode 1). |
| `CompileD3DVertexProgram` | `0x20066760` | `CVProgram_D3D::mfCompile` | Requires `"vs.1.0"` substring; copies script to `+0x50`. Dispatches `Declarations` and constant blocks. |
| `CompileD3DVertexProgramDeclarations` | `0x20065cd0` | `CVProgram_D3D::mfCompileDeclarations` | Parses D3D8 vertex declaration tokens (`D3DVSD_*`, `D3DVSDE_*`). |
| `ParseD3DVertexProgramParams` | `0x20066560` | `CVProgram_D3D` helper | Parses `Reg` + 4 components into `0x14`-byte entries at `+0x58` (mode 0) or `+0x64` (mode 1). |

## 3. Tree / Foliage Render Elements (`CREBranches`, `CRELeaves`)
Absent from `RendOGL.dll`; both use static D3D8 vertex/index buffers:

| Function | VA | Original | Vertex Format | Stride |
|---|---|---|---|---|
| `BuildTreeBranchGeometry` | `0x20056740` | `CREBranches::mfBuildGeometry` | Converts alternating-winding triangle strips into indexed triangle lists and uploads to D3D8 VB/IB. | — |
| `DrawTreeBranches` | `0x20056c00` | `CREBranches::mfDraw` | FVF `0x112` (`XYZ \| NORMAL \| TEX1`), VB `+0x58`, IB `+0x5c` | `0x20` (32B) |
| `DestructTreeLeaves` | `0x20056d50` | `CRELeaves::~CRELeaves` | Releases COM VB/IB (`+0x2c`, `+0x30`) and five `TArray`s (`+0x34..+0x6c`). | — |
| `DrawTreeLeaves` | `0x20057280` | `CRELeaves::mfDraw` | FVF `0x152` (`XYZ \| NORMAL \| DIFFUSE \| TEX1`), VB `+0x2c`, IB `+0x30` | `0x24` (36B) |

## 4. Video Textures
`CRender3DD3D::mfCreateVideoTexture` (unwind handler `Catch@200637e1`) is present only in `RendD3D8.dll`.

## 5. D3D8-Specific Cvars
See [CONSOLE-COMMANDS.md](CONSOLE-COMMANDS.md#original-direct3d-8-cvars-rendd3d8dll--27-cvars) for the complete 27-cvar table decoded from `RegisterD3D8Cvars` (`0x200673d0`) and verified live under Wine.

| Cvar | Value VA | Verified Usage |
|---|---|---|
| `d3d8_DecalOffset` | `0x20098680` | Written to `D3DRS_ZBIAS` (`0x2f`) when effector flag `0x800000` is set (`0x20054340`, `0x200548b0`). |
| `d3d8_ForceSoftwareVP` | `0x200985b8` | Checked in device creation (`0x2005dc20`) alongside `D3DDEVCAPS_HWTRANSFORMANDLIGHT` (`0x10000`) and VS version `>= 0x100`. |
| `d3d8_NoHWfog` | `0x20098630` | Read in `FUN_20068000`. |
| `d3d8_BumpType` | `0x20098428` | `0` = EMBM (default), `1` = DOT3 (broken check). |
| `d3d8_BumpMode` | `0x20098400` | Registered in `RegisterD3D8Cvars`, never read. |
| `d3d8_MipBump` | `0x20098388` | Enables 8-bit heightmap mipmaps on `0xa0`/`0xb0` bump/env layers. |
