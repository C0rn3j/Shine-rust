# SMD — model mesh and skeleton

Shine models under `models/` are binary [SPCK archives](README.md#spck-v1).
For recorded demos see [SDM](SDM.md).

## Mesh

`MModelInfo` is `0xa4` or `0xa8` bytes. Its `u32` version at `0x40` is 1.
Five consecutive `i16` counts at `0x44` describe vertices, UVs, bones,
faces and child slots, in that order. The default [effector](SES.md) name
occupies 64 bytes at `0x5c`. At `0x9c` an `i16` selects the root slot in
`MChilds`. The `f32` scale at `0xa0` defaults to 1 when zero.

| Entry | Bytes per record | Interpretation |
|---|---:|---|
| `MVertexes` | 40 | `f32[3]` position at `+0`, `f32[3]` normal at `+12`; preserve remaining 16 bytes |
| `MTexCoords` | 8 | Two `f32`s, U and V |
| `MFaces` | 16 | Three `u16` vertex indices, three `u16` UV indices, four unparsed bytes |

Each triangle corner has independent position and UV indices. To build a
single index buffer, key vertices by both. The [mesh reader](../../src/renderer/formats/smd.rs)
converts positions to `scale × (-z, -x, y)`, transforms and normalizes normals
without scale, and uses `(u, 1-v)` for texture coordinates.

## Skeleton

`MChilds` is an array of `i16` bone indices. Read the root through the
root slot, then follow each `MBones` record's child count and first slot
in `MChilds`. Each record starts with a 64-byte name.

| Info size | Bone stride | Child count / first slot (`i16`) |
|---|---|---|
| `0xa4` | `0x11c` | `0xc8` / `0xca` |
| `0xa8` | `0x124` | `0xc8` / `0xca` |
| `0xa8` | `0x144` | `0xd8` / `0xda` |

Match the decoded length against bone count × stride. The
[skeleton reader](../../src/renderer/formats/skeleton.rs) accepts 1–64
bones; the mesh can load independently if skeleton parsing fails.
All 114 local files also contain `MParents` and `MRendCmds`. Optional
sections include `MWeights`, `MJoints`, `MDepends`, `MBoneEffectors` and
`MNameEffectors`. See [TXT](TXT.md) for links to animation and alias data.
