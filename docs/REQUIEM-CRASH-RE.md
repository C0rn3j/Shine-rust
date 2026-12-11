# Requiem multiplayer load failure

## Evidence and scope

The user supplied `captures/crash_requiem_ShineLog (1).txt` and
`captures/crash_requiem_shine-rust (1).log` for a multiplayer load on
Requiem. The game log does not itself name the map, identify the texture,
include a stack trace, or include timestamps for individual renderer events.
It ends with `Assert: Shine fatal error <mSource->Data>` in
`TexProcs.cpp`, line **1491**, followed by orderly engine cleanup. The launcher
log shows the engine SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`,
the OpenGL extension and Sparks page fixes installed, and no renderer trace.
The current source verifies the renderer disk hash before installing those
fixes, but the log does not itself print that hash or identify the launcher
build; don't treat it alone as conclusive identity evidence.

## Static localization

For the connected `RendOGL.dll` baseline SHA-256
`24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`,
1491 is `0x5d3`, the line constant passed at `0x200057aa` in
`WarpWaterSourceTexture` (`0x20005730`). The other uses of the same
`mSource->Data` assertion string are Sparks line `0xe6e` and WaterPhong
line `0x705`; neither matches the recorded line.

The water procedure uses a source texture pointer at procedure +0x7c and reads
its indexed-pixel pointer at texture +0xd0. The fatal assertion is raised
when the latter is zero. `BindTextureLayerAndApplyTexgen` calls
`UpdateAndApplyTextureProcedure` (`0x200032f0`), which sets that source
texture from the layer and dispatches the procedure update;
`StepAndWarpWaterProcedure` (`0x200058b0`) calls the failing warp. This is
a reconstructed call path, not a recorded stack. The warp dereferences the
source pointer before its null assertion; the captured data assertion implies
the recorded path reached the data check, assuming matching code.

`CreateTextureFromImageObject` (`0x2007f9e0`) creates retained indexed pixels
at +0xd0 for several image formats when texture flag 0x2000 is set.
`ReleaseTextureRegistryResources` (`0x2007c2d0`) frees and clears this field.
`ClearRendererResources` can clear procedure texture links and then releases
texture resources. The log shows `Clearing memory...` twice near the assertion
and repeats OpenGL initialization, but does **not** establish that a specific
clear caused the missing data. Incorrect load flags, another texture creation
path, fallback/reuse, and cleanup/reload ordering remain alternatives.

The local installation has water procedures including `Water::lava01` in
`Data/Effectors/basic/liquid_procedures.ses`, used by several lava effectors
in `liquids_basic.ses`. Raw strings in the local `Requiem.slv` contain
lava-like names, but this is not sufficient to establish which map material,
texture, or procedure produced the captured assertion, or that this local map
matches the user's copy.

## Next discriminating capture

At the assertion or at the `WarpWaterSourceTexture` call, capture the
procedure name/type, dimensions, source texture address, texture name,
state, flags +0x48, index, +0xd0 data and +0xcc palette, and a call stack.
Also record whether the source was freshly loaded or had been cleared, the
map and renderer binary hashes, and whether the same sequence works for a
different map or when entering Requiem without a prior fullscreen/context
transition. A null-data guard alone is not a verified fix: the renderer would
need a safe texture fallback or correct recreation semantics.
