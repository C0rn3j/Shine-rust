# RendOGL structure reconstruction

Target: `Bin/RendOGL.dll`, PE32 x86, SHA-256
`24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`.
Offsets and pointer sizes below describe this binary, not a 64-bit native ABI.
Most findings are static; the separate captured run below is explicitly identified.

## Status and approach

The Ghidra inventory initially contained 82 structure names containing `Partial`.
That is a worklist, not a count of complete or incomplete layouts: a type may
have all bytes assigned while field semantics, ownership, or calling conventions
remain unknown. Some structures also have overlapping partial views.

Current inventory: 130 structures whose names contain `OGL`, all in
`/ghidra-mcp`; 114 of these contain `Partial` in their names. Counted using
Ghidra's structure-kind and case-insensitive name filters. These include helper
structures and overlapping views, not necessarily distinct original classes;
the other 16 names are not evidence of full semantic or ABI verification.

For each layout, compare allocation size, constructors, writers, readers,
destructors, array strides and relevant assembly. Keep unidentified fields
explicit; do not infer ABI compatibility from a plausible name. Prioritize:

1. Renderer/view state, dynamic lights, effectors, texture and image objects.
2. Resource archives and image formats; distinguish disk records from objects.
3. BSP, collision and terrain, then SMD/SMM animation and models.
4. Particles, procedural textures, shaders, parser/runtime helper structures.
5. Confirm ownership and function interfaces, then test against the DLL.

## Findings in this pass

### Captured loader boundary

The user-supplied `captures/opengl.txt` records one forwarding trace, not a
complete startup or draw-call trace. The selector was `RendOGL.Default`, and
the reported module base was `0x20000000`. The returned object's first word
was `0x200950d0` and its following two words were 2560 and 1600, consistent
with the statically identified vtable and video dimensions. The post-loader
interface snapshot contains `0x2000f0b0`, `0x2017e900`, `0x2017e904`,
`0x204b95c8`, `0x2049ec08`, and `0x2049ec0c` at +0xac, +0xb0, +0xb4,
+0xb8, +0xc0, and +0xc4 respectively, matching the factory's published
addresses at its preferred base.

The early snapshot includes uninitialized or stale stack values (for example
+0x2c changes from 1 to a pointer and the future output slots contain unrelated
values); it is taken before the loader prepares the factory interface. The
post-loader read is a boundary snapshot and does not establish how long that
stack storage remains valid. The log does not include a DLL hash, a vtable
call sequence, a successful draw, or shutdown behavior; matching addresses
alone do not independently establish binary identity.

### Lifecycle and effector indexing follow-up

The renderer vtable at `0x200950d0` has `HandleFullscreenActivationChange`
(`0x2007b050`) at +0x30, `ShutdownWindowsOpenGLRenderer` (`0x2007bf50`) at
+0x34, and `ClearRendererResources` (`0x2007c460`) at +0x114. These are
static observations, not a complete vtable or runtime call sequence. On
fullscreen reactivation after a display restore, the activation handler calls
shutdown with 1 and initialization with `"Hired Team"` without checking the
results. Shutdown with zero calls resource clearing with 1; nonzero calls it
with 0 and visits configuration. The initialized path clears resources before
destroying the window/context and unloading GL. Resource-clear bit 0 selects
the fuller registry teardown and subsequent font reload; bit 1 calls virtual
+0x110. Shutdown ownership and failure behavior remain incomplete.

`EffectorAllocate` (`0x20039030`) uses `0x2049ec28` as a normal-entry scan
high-water: a negative requested index appends and increments it, whereas a
specified slot is used without increment. Type 7 instead scans from the
separate value at `0x2049ec30` (initialized to 0x600) to index 0x7ff.
Consequently the published candidate count at `0x2049ec0c` is **not** this
high-water; its precise behavior and external consumers remain unknown.
`OGLEffectorPartial` +0x68 is a selector used in lightmap-related lookup,
including negative sentinel values, whose complete meanings remain open.

### Texture preparation helpers

Static inspection of `RoundTextureDimensionToPowerOfTwo` (`0x2007d1d0`)
shows signed nonpositive inputs return zero. Default mode rounds positive
inputs up, returning the bit pattern `0x80000000` above `0x40000000`.
In alternative mode, the accumulator uses a signed comparison and wraps;
inputs above `0x40000000` therefore do not terminate. The Rust model reports
that case as `None`, rather than hanging. Wine DLL-oracle comparisons pass for
terminating values -16..4096 and selected extremes, using four global mode
values. The nonterminating case is a static conclusion and is not executed.

`ExtractTextureChannelOrRgbAverage` (`0x2007d0c0`) selects green, red, blue,
or alpha, in that flag priority order, otherwise truncating the RGB mean.
The portable Rust helper models only pixel transformation, not the DLL's
allocation, unchecked dimensions or failure behavior. Neither helper is yet
connected to the incomplete renderer.

The indexed uploader (`0x2007cfe0`) continues while either dimension exceeds
one. It averages four palette entries in place, reduces each RGB sum to five
bits and indexes the inverse palette with red in the low bits. The two RGBA
paths (`0x2007c9b0`, `0x2007cd10`) stop as soon as either dimension reaches
one. The weighted path uses a 3×3 table of shifts at `0x200ac968`, giving the
center four times the weight of a corner. These are static findings.

`UpdateNearestPaletteLookupRedAxis` (`0x2008af80`) searches from the
palette color's red bin upward, then from the preceding bin downward.
It restarts the green search at each direction change but retains the
hit flag across both scans. A hit on the upward scan therefore makes
the first miss on the downward scan terminate the search.

`UpdateNearestPaletteLookupGreenAxis` (`0x2008b150`) scans upward from
the saved green coordinate, then downward from one below the saved start.
It restarts the blue search on the first row in each direction and stops
a scan on a miss after a hit. It retains the first improved row's distance,
grid and palette pointers, and distance increment for subsequent searches.

`UpdateNearestPaletteLookupBlueAxis` (`0x2008b420`) writes the palette
index only where the new squared distance is strictly smaller. Ties keep
the previous color. It searches upward for the first improvement, then
fills until the first miss. The downward pass starts one bin below the
first improvement, or one below the original start if the upward pass
found nothing. Only in the latter case does it search past misses. The
first improved bin becomes the saved starting point for the next row.

### Render elements and portal passes

`CreateRenderElementByType` (`0x2004c510`) dispatches types 5–17 through
a 13-entry table at `0x2004c800`. Unhandled types return null. Both polygon
blend variants (5 and 6) get an 8×8 default size and a single orientation
pointing at `g_aEffector_orient_bases` after construction.

`ProcessLeadingPortalSurfaces` (`0x2004b3a0`) returns the length of the
sorted prefix with effector sort order at most 1, including skipped elements.
Only kind 1 contributes candidates. Recursive passes exclude the current
surface key. The renderer groups candidates by key and entity, saves and
restores the view around the passes, and decrements `current_portal_view`
for each failed render. The pass is skipped when `view_pass_index + 1 >= 4`,
portals are disabled, or recursion is disabled during a special view.

### Render keys and queued triangle fans

`SortAndRenderQueuedEffectors` (`0x2004bb30`) appends queued 2D fans
as eight-byte key/element pairs, masking the insertion index to 16 bits.
It optionally sorts the queue, then uses bits 7–17 of each changed key
to look up the effector. Distinct keys that resolve to the same effector
stay in the same batch. Each element appends through virtual slot 1.

`SortRenderKeyPointerPairs` (`0x2004c860`) sorts unsigned keys in ascending
order. It partitions ranges larger than eight around the middle element,
defers the larger side, and uses selection sort for small ranges. Equal
keys can change order: in x86 emulation, sorting nine identical keys
exchanged elements 0 and 4.

`AppendQueued3DFanToRenderBatch` (`0x20028f60`) flushes when either
prospective count reaches its limit, then rebases indices against the
current vertex count. It ignores format bit `0x20` when selecting the
copy loop. Formats 1 and 8 use separate colors; 8 and 10 use separate UVs.
The red/blue swap runs only for interleaved colors with format bit `0x02` set.

### NVIDIA shader scripts and recorded commands

`ParseHardwareEffectorSection` (`0x20058f80`) rejects script bank zero.
Otherwise it selects draw mode 6 and allocates a pass. `VProgram` selects
an existing vertex program and `ShadeLayer` appends a pass entry. The
declaration tokens `DeclareVProgram` and `DeclarePShader` parse a named
program, delete it on parse failure, then discard the pass regardless of
the result. The token loop continues with a null pass after a declaration.

`ParseHardwareEffectorLayer` (`0x20058de0`) appends a zeroed 60-byte pass
entry and enables depth writes (`0x100`) before reading tokens. `Layer`
compiles into that entry; `PShader` looks up an existing shader and uploads
it if found. After a successful `Layer` beyond index zero, opaque maps and
depth writes each produce a warning unless effector flag bit 0 is set.
The parser returns 1 even if shader lookup fails.

`ParseOrRecordNvShaderScript` (`0x20053910`) recognizes the seven-byte
prefixes `!!RC1.0` and `!!TS1.0`. Both scanners read from a shared input
cursor. For a non-null command array the parser temporarily replaces 12
active GL callbacks, saving and restoring the current pointers. This includes
any logging wrappers already selected. The shared input, error list and saved
slots make this path non-reentrant.

`ExecuteRecordedNvShaderCommands` (`0x20053120`) reads byte opcodes followed
by packed operands. It returns one at opcode zero and zero for an unknown
opcode. The combiner stage parameter writer (`0x200537d0`) reserves 21 bytes
but copies four floats at +3, overwriting the parameter name. Replay reads
the floats at +5. Both offsets are confirmed in the matched machine code.

`ValidateAndPadTextureShaderInstructions` (`0x200552b0`) pads short programs
to four stages with opcode `0x8000`. `ApplyTextureShaderInstructions`
(`0x20055260`) selects successive texture units and then reselects unit zero.
The low 16 bits of the instruction select the operation; bits 10–13 encode
the stage within a multi-stage operation. The matched dispatch at `0x20054d10`
includes separate cases for each intermediate dot-product stage.

`ParsePixelShaderScripts` (`0x2006e460`) recognizes static and dynamic
texture shaders and combiners. `CompileAndUploadPixelShader` (`0x2006e650`)
sets the compiled flag before attempting either recording. It retains a
zero-terminated stream only when the parser returns commands without errors.
`BindOrDisablePixelShader` (`0x2006e820`) replays a retained stream or parses
the source on demand. A failed static recording can therefore take the same
bind path as a dynamic script.

`ParseVertexProgramParameterVector` (`0x20081bb0`) appends a register index
and four component pointers to the static or dynamic list. `Comp` advances
the component index. `All` loops over the remaining positions but passes
index zero on every call and leaves the next `Comp` index unchanged. The
matched upload diagnostic (`0x200822c0`) starts ten characters before the
driver's reported error position, without clamping the start to zero.

### Startup renderer allocation and initialization

The new `OGLRendererStartupPartial` is a startup-oriented overlapping view of
the renderer, not a second original object. `PackageRenderConstructor`
(`0x2007c570`) requests **0x4cc4 bytes** and clears 0x1331 dwords. The older
`OGLRendererBumpPartial` ends at +0x4304 and is only a smaller view, not the
allocation size. These offsets are PE32-specific.

| Offset | Static observation |
|---|---|
| 0x0000 | Vtable, set to `0x200950d0` during construction; destructor switches to the base vtable. |
| 0x0020 | Empty three-word byte-array header; base destruction removes its contents and frees its storage. |
| 0x4300 | Feature flags; cleared in Windows GL initialization. |
| 0x430c, 0x4314 | Constructor writes -1; purpose unknown. |
| 0x4398 | Windows GL initialized flag: constructor writes zero, successful initialization sets one, and shutdown tests and clears it. Constructor also clears 0x439c through 0x4cb3. |
| 0x4410, 0x4414, 0x4418, 0x441c | Borrowed pointers returned by `glGetString` for renderer, vendor, version and extensions, respectively. Their context/driver lifetime must be respected. |
| 0x4ca0 | `glGetIntegerv(GL_MAX_TEXTURE_SIZE)` output; a configured limit may reduce the separate effective global limit. |

Assembly at `0x2007c7da`–`0x2007c7de` passes the allocated object in ECX
and pushes two arguments to `InitializeRendererCore` (`0x200555b0`); the
callee ends with `ret 8`. The constructor's normal body does not read those
two stack arguments. Their original meanings and exceptional paths remain
unknown; the prior decompiler's `unaff_ESI` and `unaff_retaddr` expressions
were not reliable argument descriptions.

#### Factory interface and startup vtable

The x86 cdecl factory takes two words and an interface pointer. Ghidra's
`OGLFactoryInterfacePartial` records the verified offsets, with unknown regions
left uninterpreted. The interface supplies the allocator object (+0), system
driver (+8), mutable full renderer selection (+0x2c), and a special non-GL
mode value (+0x60). The flag's original semantics and all supplied pointers'
lifetimes remain unresolved. The allocator object's vtable has allocation,
reallocation and free slots at +0, +4 and +8; their complete contracts and
error behavior need more work.

The factory writes pointers to live renderer state into the interface:

| Offset | Static observation |
|---|---|
| +0xac | Code address `0x2000f0b0`, a renderer model-related wrapper; its full signature is not yet established. |
| +0xb0, +0xb4 | Addresses of the model registry's items pointer and count at `0x2017e900` and `0x2017e904`. |
| +0xb8 | Address `0x204b95c8`, texture registry storage. |
| +0xc0, +0xc4 | Addresses `0x2049ec08` and `0x2049ec0c`, associated with the effector registry; the second field's exact meaning is not verified. |

These are addresses of mutable storage, not snapshots; the engine copies them
after factory success. The interface itself is a caller stack object, while
the renderer stores individual supplied pointers globally. Cross-DLL ownership
and shutdown ordering still require verification.

Additional renderer-side interface evidence:

| Offset | Static observation |
|---|---|
| +0x0c, +0x18 | Filesystem-like object and system-resource selector. Font loading calls object vtable +0x18 with a filename, selector and output buffer; exact API remains unknown. |
| +0x50 | Pointer to a word cleared by `ClearRendererResources`; its full meaning is unknown. |
| +0x70 | Callback used by `EffectorCompileLightStyle` with a lightstyle identifier and string. |
| +0x7c | Cdecl callback invoked with renderer cvar descriptors during registration. |
| +0x84, +0x88 | Cvar lookup by name and string-setting callbacks, respectively. Return and failure semantics are not fully established. |
| +0x9c, +0xa0, +0xa4 | Addresses of engine-provided HWND, HINSTANCE and WNDPROC storage. Renderer writes the created window handle and reads the latter two values. |

`OGLTextureRegistryPartial` describes the count/high-water word at
`0x204b95c4` and the fixed 4096-pointer table starting at `0x204b95c8`.
Resource cleanup frees associated buffers and resets the count but keeps
texture records available for reuse. The precise count invariant is still
unclear. `OGLEffectorRegistryArrayPartial` describes the three-word array
header at `0x2049ec08`: initialization allocates and clears 2048 entries and
sets capacity to 2048. The middle word is a **candidate** array count; its
updates and relationship to the separate active-effector count at `0x2049ec28`
remain unproven. These structures are Ghidra analysis views, not yet tested
Rust ABI declarations.

`OGLRendererVtableStartupPartial` describes two startup entries. The base
vtable at `0x20094f74` and the OpenGL vtable at `0x200950d0` each contain
87 slots. `decomp/include/ogl_renderer_slots.inc` distinguishes inherited
methods from overrides using the base table's `_purecall` entries. The COFF
verifier resolves methods by name and checks both tables, including the
weak aliases for the deleting destructors. Some method signatures remain
provisional. Slot +0x28 (`0x20055590`) is a thiscall
scalar-deleting destructor, cleaning one stack word, destructing the object and
freeing it through the supplied allocator if bit 0 is set. Slot +0x2c
(`0x2007b0d0`) is the thiscall driver initializer, taking one string pointer
and reporting success as nonzero. Its special non-GL branch still initializes
effectors; it is not an implemented Rust rendering mode.

The factory clears the allocation *before* testing it for null. A null return
would therefore be written through before that test unless allocator behavior
precludes it; failure behavior has not been runtime-tested. Construction also
registers renderer configuration variables and sets `FX_GLIDE_NO_SPLASH=0`.
`InitializeRendererCore` separately clears 0x918 bytes starting at +0x439c.
During destruction, `DestructRendererCore` (`0x20055490`) unregisters
variables, restores the base vtable and clears the byte array at +0x20.
The cleanup handlers distinguish the array's reserve, range removal and
storage-release steps. The checked byte accessors permit index `count`.

The factory also acquires procedural lookup tables (`0x20023840`). The
first user initializes 901 sine samples at tenths of a degree and a
128-byte inverse-square-root table, overriding entry 64 with 255.
`LookupProceduralSinCosQuadrant` (`0x200239b0`) normalizes negative
angles modulo 3600 and returns two doubles through caller-provided storage.
`InterpolateProceduralSinCos` (`0x20023920`) blends consecutive samples.

`InitializeRendererWithDriverFallback` (`0x2007b0d0`) tries an explicit
driver first, then `Opengl32`, `3dfxOGL` and `3dfxVGL`. A missing or empty
suffix starts with `Opengl32`. A suffix beginning with `auto` or equal to
`Default` (case-insensitive) also enables a final `*.dll` search after
the three built-in choices fail. The search skips directories and names
beginning with a dot, and closes the handle on success or exhaustion.

The same function has a special non-GL branch that
sets an effective texture limit of 256 and initializes effectors; the meaning
of its controlling engine input remains unverified. On the normal path,
Windows initialization resolves GL functions, selects a mode, detects
capabilities, initializes GL state, reloads textures, initializes effectors
and loads fonts. This is static ordering, not a demonstrated native startup.

#### Startup fonts and default textures

`LoadRendererFontsAndGlyphMetrics` (`0x20044f90`) runs during GL startup
and again when `ClearRendererResources` receives flag 1. It reads a signed
count and eight-byte glyph records from `.ofs` files. Counts above 255
are rejected. The first glyph supplies line height. Missing texture
dimensions fall back to a 256×256 atlas when no texture is found.

The renderer contains font slots beginning at +0x38 with a 0x858-byte
stride. The bounded name-table traversal permits eight entries, while the
shipped table contains `Font_medium`, `Font_large`, `Font_Menu` and
`Font_BoldMenu`, then a null pointer. Eight physical slots are inferred from
the bound and stride, not proven by a declaration in original source.
`OGLStartupFontPartial` records the slot index at +0, name region +4..+0x43,
effector pointer +0x44, inverse texture dimensions +0x48/+0x4c, a widened
signed word from the first glyph at +0x50, constants 2 and 4 at +0x54/+0x5c,
count at +0x58, and up to 255 eight-byte metrics starting at +0x60. The name
extent follows the next observed field, not a checked copy bound; effector
ownership remains unverified. `SelectRendererFontIndex` (`0x20058bd0`)
maps indices outside 0..3 to zero. The glyph accessors (`0x20058c20`,
`0x20058c70`, `0x20058ca0`) index by character code minus 33 and sign-extend
the last two shorts of each metric as width and height.

`DrawScaledFontGlyph` (`0x20045880`) occupies slot `+0x0c` in both
renderer vtables. It subtracts 33 from the character code and uses metric
zero for out-of-range indices. The fourth argument passes through to
`QueuePartialEffectQuad` as a pointer to four color floats. After the
draw, it reloads the signed glyph width and returns it in EAX, scaled
and truncated to an integer when the horizontal scale differs from one.

`WrapFontTextFromCurrentCursor` (`0x20045250`) reloads the screen cursor
after a line break. `MeasureAndWrapFontText` (`0x20045550`) starts each
line at zero. Both update the maximum width before testing for overflow.
If a space was saved, they copy up to that space and resume just after it.
Without a saved space, the copy ends before the overflowing glyph and
the next line starts after it, dropping that glyph. These are static
observations from the wrap branches at `0x20045447` and `0x2004573d`.

`LoadRendererFontsAndGlyphMetrics` (`0x20044f90`) resolves the effector through
vtable +0xf4, skips a rejected effector with flag 0x10000, then loads a
same-name `.ofs` file. It accepts a signed count below 256 and reads one
8-byte record per positive count, without checking read results. A negative
count passes the upper-bound check but causes no metric reads; behavior after
that is not runtime verified. If no suitable texture dimensions are found it
uses 256×256. At least one accepted metric file makes the loader return true;
normal Windows initialization fails if it returns false.

Read-only inspection of the four supplied files in `NMG/HTT/Data/System/`
found each is 1788 bytes: a little-endian count of 223 followed by exactly
223 eight-byte records. This validates framing for these assets only; it does
not establish glyph field semantics or exercise the DLL.

`InitializeDefaultAndFogTextures` (`0x20080ad0`) loads `T00/notex`,
`T00/white` and `Lens/dot_r` into renderer +0x4378, +0x437c and +0x4380.
The slash spelling is present in the DLL at 0x200acac4, 0x200a31b8 and
0x200acab8 respectively; earlier underscore spellings were incorrect.
At 0x2007d230 the renderer normalizes slashes, constructs an archive name
with `.stx`, and calls the engine object's vtable +0x18 to combine it with a
directory. Complex names and the selector's ownership remain unverified.
In the engine, the startup interface +0x0c points to `CRealShineApp`;
its vtable +0x18 implementation at 0x10147aa0 joins the supplied directory
and filename into the caller's output, or copies the filename when the
directory pointer is null. It has no output capacity argument. This is path
construction, not evidence that the file exists or that the Rust renderer
can safely call it with arbitrary inputs.
The experimental Rust initializer copies the interface +0x14 directory as a
bounded ASCII string, reads the two startup archives with size limits, and
decodes the three source textures before its temporary WGL probe. It joins
paths itself rather than invoking the unchecked engine path method; non-ASCII
directories and missing archives fail closed. WHITE can be drawn by that
temporary probe; the engine-directory diagnostic also draws NOTEX and verifies
one nearest-filtered source sample. These source pixels are not published as
registry entries and are not claimed to match the DLL's quantized uploads.

The frame methods are vtable +0x3c (`BeginOpenGLFrame`, thiscall with four
stack words) and +0x40 (`EndOpenGLFrameAndSwapBuffers`, no stack words).
The former stores the second argument at renderer +0x4cb4 and chooses
back-left for negative or unordered stereo separation, back-right for
positive, and the configured front/back buffer for zero. The latter skips
swapping when the configured string is `GL_FRONT`, independently of stereo
separation. Rust models these decisions and uses the ordinary back-buffer
case in its isolated repeated-frame probe; it does not yet implement either
engine-facing frame method or the original cvar, viewport, driver and logging
side effects.

The archive decoder retains the raw 256-entry palette and indices for format 0
and expands formats 2 and 3 as source pixels. The format-0 loader scans every
palette alpha byte, including unused entries, when setting flag 0x4; palette
channel order also depends on the GL format global. Retained raw source data
does not yet implement that renderer allocation, conversion, or lifecycle.
It generates `T00_fog` at +0x4388 as 256×32 four-byte pixels: RGB bytes are
255 and alpha comes from `LookupFogFactor`, multiplied by 255 and converted
via x87/`ftol`. Its exact rounding and exceptional behavior remain untested.
Texture-registry ownership of the stored pointers is inferred, not fully
verified; +0x4384 remains unknown. `ClearRendererResources` reloads the
fonts after its full-resource-clear branch, so startup and reload must not be
treated as independent ownership lifetimes.

#### Configuration, texture filters and effector manager

The new `OGLConsoleVariablePartial` is a 0x28-byte view matching the earlier
engine-side `ShineConsoleVariable` reconstruction. In this DLL, static
descriptors such as `gl_MaxTextureSize` at `0x200a6018` have name/default
pointers at +0/+4 and flags at +8; their 0x28-byte spacing and reads at +0x10
support this cross-DLL view. The numeric/string caches and four list links are
carried over from the earlier engine analysis, not independently established by
this pass. `OpenGLRegisterConfigurationVariables` passes descriptors to the
engine-supplied callback; `0x20055da0` is a tiny local callback that ORs bit 2
into the descriptor's flags. Video-mode setup clears that bit on selected
variables. Exact flag and registration ownership semantics remain open.

`VisitRendererConsoleVariables` (`0x200468f0`) visits 82 shared descriptors
once per guard cycle. `OpenGLRegisterConfigurationVariables` (`0x20055e50`)
calls that visitor before the 49 GL-specific descriptors. The change and
unregister paths temporarily replace the callback and reset the shared guard.
`decomp/include/ogl_cvars.inc` records the defaults and flags in storage
order. The order of callback calls is independently checked in the compiled
code, including the final `r_CompressTextures` call in the shared group.

The 0x0c-byte `OGLTextureFilterOptionPartial` represents the six entries at
`0x200ac868`: a name pointer and GL minification/magnification enums.
`SetTextureFilterByName` (`0x200805e0`) compares names case-insensitively,
stores the pair at renderer +0x4c8c/+0x4c90, and updates eligible registered
textures. The six min/mag pairs are `NEAREST`/`NEAREST`, `LINEAR`/`LINEAR`,
`NEAREST_MIPMAP_NEAREST`/`NEAREST`,
`LINEAR_MIPMAP_NEAREST`/`LINEAR`,
`NEAREST_MIPMAP_LINEAR`/`NEAREST`, and
`LINEAR_MIPMAP_LINEAR`/`LINEAR`. Existing Ghidra data at the descriptor and
table addresses was preserved; these new types were not overlaid on it.

Both driver-fallback and normal GL startup pass the separate global object at
`0x2049cbf8` to `EffectorsInitialize` (`0x200367a0`); it is **not** the
renderer. The new `OGLEffectorManagerHeaderPartial` only describes its first
12 bytes: +8 is tested and set as an initialization guard, and
`ClearEffectorRegistry` (`0x20036640`) resets it. The complete object's size
and first two words remain unknown. Initialization reserves 0x800 effector
pointer slots, loads script directories, constructs defaults, and calls the
client-effect virtual method at +0x38 on applicable existing entries. The
default effector uses the renderer's white texture. An optional large-array
allocation is followed by a clear without a visible null guard; allocator
failure behavior and reachability have not been tested.

#### Windows window, display and gamma state

The startup view now embeds three partial layouts; these offsets describe the
original 32-bit Windows object and are not portable Rust handle layouts:

| Renderer offset | Observation |
|---|---|
| 0x439c | Display-mode-changed flag; set after successful fullscreen display change and cleared when desktop mode is restored. |
| 0x43a0 | Driver classification: 0 for a name containing `opengl32`, 2 for `3dfxogl`/`3dfxvgl`, otherwise 1, on the inspected context path. |
| 0x43a4 | Governs acceptance of a `gdi generic` renderer; on the standard driver path it is derived from the chosen pixel-format flags or `gl_AllowSoftware`. Other paths need checking. |
| 0x43a8–0x43b3 | Desktop color bits, width and height from `GetDeviceCaps`. |
| 0x4420–0x446f | Window title buffer, written by `window_open.cpp` and passed to `CreateWindowExA` in `window_create.cpp`. The next field bounds the inferred 80-byte array. |
| 0x4470, 0x4474 | Engine-provided instance handle and window procedure. |
| 0x4478, 0x447c | A fullscreen-related word of unresolved meaning and a legacy Windows-version flag, respectively. |
| 0x4480, 0x4484, 0x4488 | Renderer device context, GL rendering context and window handles. |
| 0x448c–0x468b | Two 256-byte tables: generated gamma values and an identity table. |
| 0x468c–0x4c8b | Saved device gamma ramp: three consecutive arrays of 256 16-bit channel values. |

`CreateWindowsRendererWindowAndContext` (`0x2007a4c0`) registers a class using
the supplied instance/procedure, creates and publishes the window handle,
then initializes the pixel format and GL context. Its failure path calls the
window/context teardown. `DestroyWindowsRendererWindowAndContext`
(`0x20079f90`) makes no context current, deletes the GL context, releases the
window DC, destroys the window, unregisters the class, and restores the
display mode if the flag is set. It clears its own handles even when deletion
or release fails; clearing the separately published window handle is not
observed in that function. Error callbacks and failure recovery have not been
runtime-verified.

`CaptureAndValidateDeviceGammaRamp` (`0x20079b50`) fills the saved ramp and
sets feature bit 0x10 on success; one standard API path performs additional
endpoint checks. `UpdateRendererGammaTables` (`0x20079da0`) generates the byte
tables. `SetDeviceGammaRampFromByteTables` (`0x20079cd0`) duplicates each
8-bit channel value into both bytes of a 16-bit ramp entry; normal shutdown
conditionally restores the original saved ramp. Exact x87 gamma calculation,
driver-specific behavior and failed capture/restore paths need runtime tests.

Assembly at `SetWindowsDisplayModeAndCreateWindow` (`0x2007a720`) saves the
renderer from ECX. The current Ghidra prototype omits this implicit object,
so `local_18` in its decompilation is not a trustworthy local variable.
The three stack arguments describe fullscreen, width and height.

#### Optional Windows pbuffer and lightmap updates

`OGLWindowsPbuffer` is a 0x18-byte auxiliary object, allocated separately
from the renderer. `ConstructWindowsPbuffer` (`0x2006de00`) zeroes the
DC/context/pbuffer handles, stores flags and requested width/height, and
**returns the object in EAX**, despite its current void Ghidra prototype.
`InitializePbufferAndSecondTextureUnit` (`0x2005fab0`) is referenced from
vtable slot `0x20095654`; it requests a 128×128 pbuffer with flags 1 when
both relevant extension indicators are present. Missing extensions or a
failed initial creation still lead to second-texture-unit setup.

The format-selection code uses flag 0x02 to request color-index rather than
RGBA, 0x04 for double buffering, and 0x08/0x10/0x20 for at least one depth,
stencil and alpha bit, respectively. Flag 0x01, set by the inspected
initializer, is not used in that selection code. Requested dimensions are
replaced by the results of WGL width/height queries. Pixel-format result count
and the first dimension-query result are not visibly checked locally.

`CreateWindowsPbufferResources` (`0x2006dec0`) receives the object in ECX
**and a stack argument** controlling list sharing, then ends with `ret 4`;
its existing prototype omits that argument. It captures the current DC and
rendering context, chooses a format, creates the pbuffer, gets its DC, creates
a GL context and optionally shares lists with the captured context. The
inspected initializer and lost-buffer recreation both pass zero for list
sharing. It returns the second, height-query result. Its partial failure
paths leave cleanup to the caller.

`DestroyWindowsPbufferResources` (`0x2006de30`) uses a non-null pbuffer
handle to gate deletion of the GL context, release of the pbuffer DC and
destruction of the pbuffer. It neither checks each individual handle/return
value nor clears its fields. `RecreateLostWindowsPbuffer` (`0x2006de60`)
tests the *output* of the `WGL_PBUFFER_LOST_ARB` query, not the misleading
decompiler temporary; if lost, it destroys and recreates without inspecting
the creation result. Stale handles after a failed recreation and consequences
of a repeated cleanup are static possibilities, not runtime-confirmed defects.
The initializer also calls creation with ECX zero if its 0x18-byte allocation
returns null; allocator behavior and reachability are unverified.

`UpdateLightmapTextureStyles` (`0x2005fbe0`) uses the pbuffer when present
and successfully made current, then restores the main renderer context; its
other branch performs a CPU update. This is a useful separation for an early
portable renderer, but pixel-equivalence and context-failure handling require
DLL-backed tests. The initializer's own omitted stack argument and the
lightmap function's decompiler stack/register artifacts remain unresolved.

#### BSP light-style disk records, runtime records and queues

`LoadBspLightStyles` (`0x20010890`) reads `SLStyles` in 0x18-byte
records, calls an engine conversion callback on each word, and creates
0x34-byte runtime style records. The new `OGLBspDiskLightStylePartial` keeps
the disk representation separate from the existing `OGLLightmapStylePartial`:

| Disk offset | Runtime offset | Observed use |
|---|---|---|
| 0x00 | 0x00 | Style-table index. |
| 0x04, 0x08 | 0x10, 0x14 | Destination lightmap rectangle x/y. |
| 0x0c, 0x10 | 0x18, 0x1c | Rectangle width/height. |
| 0x14 | 0x20 | Offset into copied `SLStyleData`, converted to a borrowed pointer to three-byte pixels. |
| — | 0x04–0x0f | Cached style RGB, initially zero. |
| — | 0x24 | Unknown word, zeroed with the allocation on this path. |
| — | 0x28, 0x2c, 0x30 | Generated atlas texture pointer and atlas x/y placement. |

`OGLLightmapStyleGeometryPartial` represents the runtime tail and is embedded
in the existing partial style type. The loader allocates the style array at
model +0x1e8 and copies the data lump into an allocation at +0x1f4; the model
destructor frees both. Each style's +0x20 points *inside* the data allocation,
so it must not be freed separately. On a global channel-order branch the
loader swaps the first and third bytes of each three-byte pixel. The precise
engine conversion callback and atlas texture ownership are not independently
verified here.

The new `OGLBspSurfaceLightmapPartial` captures the 0x34-byte runtime surface
view relevant to lightmaps. `LoadBspSurfaces` sets +0x1c to a lightmap index,
+0x20 to the style count and +0x24 to a borrowed slice of the model style
array. `QueueLightmapIfStylesChanged` (`0x200460b0`) compares three cached
floats against a 16-byte-stride global style table and, when changed, prepends
the surface to a lightmap-indexed list using surface +0x30. The pbuffer and
CPU update branches consume those queued records. Existing decompiler
recovery problems and x87 unordered comparisons mean the exact behavior for
NaNs must not be inferred from C pseudocode.

`AllocateLightmapAtlasRectangle` (`0x20010c90`) uses 128 skyline columns;
the loader packs RGB rectangles into 128×128 RGBA atlas images with alpha
255 and uploads when an atlas fills. There is no visible local validation
that a disk RGB offset plus its rectangle data fits the copied lump, nor that
the surface's style range or queue's style-table index is in bounds. These
are inspection limits for malformed input, not proven reachable defects.
The loader's stack/register artifacts, atlas failure path, and CPU/GPU pixel
equivalence remain untested.

The separate `SLighting` static-lightmap lump is read by
`LoadAndConvertBspStaticLightmaps` (`0x20010490`): each complete 0xc000-byte
RGB image becomes a 128×128 RGBA image. In its normal color mode, x86
instructions at `0x20010721` shift the three channels by the difference
between renderer and map overbright settings; if their bitwise OR exceeds
255, they are all scaled by 255 divided by the largest channel using integer
division. Alpha is 255, and a global format flag swaps red and blue. The
separate debug color mode and unusual shift/overflow cases remain unresolved.
`src/rendogl/lightmap.rs` models the normal conversion for shifts 0–15,
the atlas skyline, record-order swaps in the shared style-data copy, and
bounded atlas assembly. It rejects malformed lengths and dimensions instead of
reproducing unchecked DLL behavior. Atlas images begin zeroed in Rust and
retain their earlier contents between uploads; the original first image's
unwritten bytes are not established. `LitGeometry::parse` reads these resources
alongside geometry with explicitly supplied shift and channel order. The
offline model was exercised on extracted map files, not compared against the
DLL. The default-on experimental renderer path (disable with
`SHINE_SLV_LIGHTMAP_PREVIEW=0`)
uploads static lightmaps with assumed shift zero and RGB order, then draws
preview surfaces using lightmap UVs. Direct archive-image wall materials are
also attempted in the experimental preview. `ResolveBspSurfaceMaterials`
(`0x20012600`) resolves material effectors and divides base UVs by the chosen
image dimensions for element types 1 and 2; type 3 is not scaled in that
block. `EffectorCompileLayer` (`0x2003ced0`) distinguishes ordinary texture,
environment and lightmap coordinate generation. The preview supports one
static-map layer with ordinary UVs, optional identity color/alpha, and a
limited opaque Params subset. It also recognizes the extracted `enter.SLV`
scripts' `$lightmap` then diffuse `DST_COLOR ZERO` pattern, and a static map
with `ShineMap ( NoLightmap )`; material-name metadata is not executed. The
preview renders the multiply in reverse order, so equivalence is not established.
The layer compiler zero-initializes RGB and alpha modes and maps explicit
Identity to zero; `GenerateShaderStageVertexColors` (`0x2004a2d0`) fills
batch colors with opaque white for RGB mode zero and leaves alpha opaque for
alpha mode zero. The supported scripted base layers therefore use white in the
preview; direct-image fallback still uses approximate vertex colors. This is
static evidence, not an in-game comparison. The extracted map test
classifies 21 direct, 4934 supported scripted, 198 omitted zero-alpha clip
records, 112 flare-omitted fallbacks, 31 sequence scripts, and 279 unsupported scripted
texture-info records; this is not visual coverage or a DLL oracle. Cull, mipmap and dynamic-lighting directives
in that subset are accepted as approximations, not fully implemented. It skips
other script-defined and flag-4 materials, substitutes
vertex-color/lightmap-only geometry for missing sources, and approximates
lightmap composition with a second multiplicative pass. It does not implement
dynamic styles or original effectors, and does not
discover the renderer's real overbright settings. It is not a DLL-equivalent
rendering path and has not been runtime-verified.

The extracted `T00/CLIP` script uses `SRC_ALPHA ONE_MINUS_SRC_ALPHA` with
fixed alpha zero and a separate `NoPortalBlend` setting. The preview omits
this exact script instead of drawing unsupported fallback geometry. This is a
visual approximation: portal handling and its original depth effects are not
implemented.

The numbered sequence loader (`0x2003f840`) parses the first and last frame
numbers and loads them ascending from the first. Its constructed printf format
uses the number of `#` characters as minimum decimal width and preserves the
suffix after the end number. The preview supports those forms within its bounded
range; padded and suffixed examples have synthetic tests only. It recognizes a
bounded lightmap-then-diffuse sequence form and selects loaded frames using
the scene clock; if any frame is unavailable it keeps the first. Animated
surfaces are drawn separately from the static display list. This timing,
clock origin, pass ordering, performance and runtime behavior are not verified.
The extracted `TeleDownN02` script and its first
`T14/tlpr01b0` texture were checked offline, not against runtime output.
The extracted `tablo1` script and `scifi/stab1` source were also checked;
its recognized static environment overlay remains enabled in the preview.
The extracted `JumpArowN01` unlit additive sequence and all four source
textures were checked offline. Its narrow script form is drawn with ONE/ONE
blending, opaque-depth testing and no depth writes in a separate preview pass;
timing and ordering relative to other translucent surfaces and models are
approximations, not verified against the original renderer.
The extracted `LightingN17` sequence and its seven source textures were also
checked offline. It uses the same additive pass; its `NoPortalBlend` and
lighting metadata are not implemented. Portal behavior and appearance remain
unverified.
The extracted `LightingN04` black base and additive environment texture both
load offline. The preview renders the environment layer additively with
camera-dependent coordinates and approximates its scripted turbulence.
The original dispatcher table selects `ApplyPositionWaveToTexcoords`
(`0x20043ec0`), which adds sine-table offsets based on `(x+z)/1024` and
`y/1024`, plus global time times frequency; the script supplies scale 0.45,
start 0 and frequency 0.1. The preview uses a continuous sine and scene clock
instead of the DLL's lookup and global clock. Its appearance, coordinates,
clock, table rounding and pass ordering have not been compared in-game.

The extracted `TlN03` effect is an unlit single texture layer using
`SRC_ALPHA ONE_MINUS_SRC_ALPHA` and fixed alpha 0.3. The preview recognizes
this exact form and draws it after opaque surfaces, without depth writes and
with approximate far-to-near surface-center sorting. Ordering of intersections,
depth state equivalence and the visual result have not been verified. Scene
models are drawn later and are not correctly composited through this glass.

The bounded `TransHole` pattern draws the diffuse texture with alpha test
`GEQUAL 0.5` and depth writes, then applies the lightmap with depth `EQUAL`.
The observed LMRes 16 and 64 forms are accepted; the extracted `T00/PORTAL`
uses the latter with `T12/empty`, whose decoded source pixels all have alpha
below the threshold. This does not implement portal rendering or establish
the renderer's final uploaded alpha or in-game behavior.
`EffectorCompileLayer` (`0x2003ced0`) encodes `GE128` as `0x40000000`;
`OpenGLApplyPackedRenderState` (`0x20055670`) maps it to that GL alpha test.
This is recorded in Ghidra's `OGLEffectorLayerPartial.state_flags` comment.
The preview still multiplies the lightmap in a later global pass without
reapplying the texture mask, so coincident depth values can cause artifacts;
color, culling, and original material sorting are not matched.

### Effector: `OGLEffectorPartial` (0x130 bytes)

Environment UV investigation: `EffectorCompileLayer` assigns texgen 3 for
Environment, and `GenerateAndModifyLayerTexcoords` (`0x2004a040`) dispatches
through `0x204ff3f8`, initialized from `0x200ab368` to code at `0x20043bc0`.
The scalar code computes a normalized difference from a global view vector to
vertex position, reflects it using the batch normal, and maps its Y and Z
components to UV. The normalization uses an approximate inverse square root.
Scale modifier tag 5 dispatches to `0x20043f90`, multiplying U and V by the
two floats compiled at `0x2003be00`. Ghidra now records the tag mapping and
the 12-byte `OGLTexCoordScaleModifier` layout. The Rust
`environment_texture_uv` models this calculation with exact normalization and
rejects invalid or coincident inputs; coordinate-space provenance and runtime
equivalence remain unverified. The preview draws a bounded static environment
overlay in a per-frame pass after the cached base and lightmap display list;
it approximates alpha with GL_MODULATE and does not implement full material
sorting or portal-specific behavior. It has not been runtime-verified.

`EffectorCompileParams` (`0x2003ab10`) writes culling at +0x10:
Front=0, Back=1, and None/TwoSided/Disable=2. At +0x18 it maps
Opaque=3, Decal=4, SeeThrough=5, Banner=6, UnderWater=7, Water=8,
Additive=9, FogOnly=12 and Nearest=15; Portal selects 1. Numeric sort
values are adjusted by 6 and checked against 1..15. These observations are
also recorded in Ghidra field comments; the preview does not implement these
sorting and culling semantics.

`EffectorAllocate` at `0x20039030` allocates and clears 0x130 bytes;
`DestructEffector` at `0x20036090` is the primary cleanup evidence.

| Offset | Static observation |
|---|---|
| 0x0c | Secondary flags tested in rendering and sequence handling. |
| 0x10 | Value passed to `SetCullModeCached`. |
| 0x18 | Render sort class; class 1 is processed in the portal path. |
| 0x74–0x7f | Pointer/count/capacity for 0x38-byte layer records. Each record may own layer objects and extra allocations. |
| 0x80–0x8b | Owned pointer/count/capacity for 0x20-byte vertex-deformation records. |
| 0x110 | Client effect object, destroyed through its virtual function. |
| 0x120–0x12b | Pointer/count/capacity for owned hardware pass-group pointers. |
| 0x12c | Optional pointer to 0x114-byte surface/light settings, freed in destructor. |

`ParseEffectorSurfaceAndLightSettings` (`0x2003ee00`) reads the `ShineMap`
block. Its keyword IDs and switch targets identify `MapTexture` (30) as the
64-byte field at `OGLEffectorSurfaceSettings` +0x0c and `SunParms` (24) as
the 128-byte field at +0x68. The copy sites have no local length check.
Source-string limits and allocation failures remain untested.

`EffectorCompileScript` passes the parsed integer after `Orient` and the
block text to `EffectorCompileOrient` (`0x2003ebe0`). The index selects one
of 64 bases. `ParseSkyLightningSettings` (`0x2003a820`) also takes block
text. It sets defaults for distance, delay, sound delay and volume, then
duplicates a single parsed value across both ends of a range. When the
lightmap build array exists, it copies the lightning settings to the entry
selected by the effector index.

### View and light

`ApplyOpenGLDynamicLights` (`0x20060580`) reserves light slot 0 for
the sun. It skips frame lights with flag bit 0 set and uses slot `i + 1`
for each remaining light, leaving holes. `ConfigureAndEnableGlLight`
(`0x200604a0`) adds `GL_LIGHT0` (`0x4000`) to the slot and uses that
OpenGL enum directly as the x86 shift count for `enabled_light_mask`.
The hardware uses the low five bits. The disable path checks slots 0–7.

`ComputeVertexSpecularRgb` (`0x20042aa0`) squares the nonnegative
view/reflection dot product twice, scales by 255, rounds and caps the
highlight at 255. A negative dot gives zero highlight. Each channel then
adds one quarter of the corresponding integer sun color. These final
byte additions wrap: a highlight of 255 plus a channel offset of 1
produces 0. The routine leaves alpha untouched.

`AccumulatePointLightSpecularAlpha` (`0x20042840`) normalizes the
light direction while retaining the squared vertex-to-light distance
for the cutoff and attenuation `(radius - distance²) / radius`.
`ComputeVertexSpecularAlphaWithPointLights` passes the active light's
`radius` field directly. These routines do not establish whether the
producer already squared that field. The contribution saturates the
vertex alpha byte at `+0x0f` to 255 on overflow.

`OGLViewStatePartial` is copied in 0x1a4-byte blocks at `0x20057030`. In the
main-view construction at `0x20058370`, +0x0c holds a forward vector, +0x18
holds a negated second angle-derived vector, +0x24 receives a third vector, and
+0xd0 is initialized from the view origin. The exact coordinate handedness and
the role of the second origin in portal views need confirmation. The nested
`OGLViewOrientationPartial` retains these offsets and leaves the rest unknown.

`OGLDynamicLightPartial` has stride 0x38. At +0x0c are three floats used as RGB
contributions (`0x20049420`, `0x20073200`); +0x18 is used as a radius in
frustum/BSP and projected-light calculations and squared in point-light
intensity. +0x28 is a working position: `0x20047b80` copies the world position
there, while `0x20047be0` transforms it to object space. Color scaling and
potentially inconsistent distance comparisons still require verification.

### Model registry and resource loading

`FindOrCreateModelByName` (`0x2000e9c0`) compares names case-insensitively.
The first lookup reserves slot zero for `"NULL model"`. A new entry remains
marked for loading until `LoadModelAndRelatedLods` (`0x2000f0d0`) clears
that flag, before opening the resource. BSP files resolve through the model
path; SMD and SMM files resolve through the texture path. An optional missing
BSP returns the model, while missing SMD and SMM resources return null.

The SMD and SMM loops probe numbered levels 1 through 15 in order and stop
at the first failed open. Each probe opens the resource before checking
the registry. A registry hit bypasses deletion of that resource. On a miss
the SMD path constructs a new model; the SMM path at `0x2000f725` uses EBX
as the destination without a corresponding allocation. The latter path's
runtime behavior remains untested.

`LoadSlvBspModel` (`0x20012d40`) accepts versions 50 and 51. The former
expands 76-byte `STexInfo` records to the 104-byte form. The inline
`SLeafBrushes` loader checks divisibility by two but counts and copies
four-byte indices. `SObjects` is copied at its exact byte length. The
model's loaded flag is set after surface material preparation.

### SMM mesh selection and compressed vertices

`DrawMeshNormalLines` (`0x20072510`) draws one GL line per vertex. It
advances the position by the mesh vertex stride and the normal by four
floats. The endpoint is `position + normal * r_NormalsLength`. The scale
comes from `0x200a46d4`, the float field of `r_NormalsLength`. The separate
`r_ShowNormals` setting enables normal data in the vertex format.

`SelectCullAndQueueMeshModel` (`0x2000e070`) measures the distance between
the local view origin and the scene entry's origin. It divides by
`r_MeshModelLodBias`, truncates and follows `pNext_lod` until the requested
level or the end of the chain. `CullMeshModelAgainstFrustum` (`0x2000d2c0`)
then uses frame zero for both frame pointers. The compiled comparison of
the same register against itself leaves a two-frame path in the DLL. The
reachable path takes each minimum from the frame translation and adds
255 times the scale for the maximum. A common outside bit across all eight
transformed corners rejects the mesh. The function returns a full-width
integer. The visible counter advances even if the selected mesh is null.

`EmitModelSurfaceToRenderBatch` (`0x2000d5f0`) passes the same compressed
vertex pointer three times to `BlendCompressedMeshVertexPositions`
(`0x2000d510`). The helper reads three unsigned position bytes per four-byte
record from each of the first two streams. It writes XYZ at a 32-byte stride,
leaving the other five words untouched. The call site supplies the mesh in
ECX; the helper itself uses only the stack arguments. The fourth input byte
and the unused third stream have no demonstrated role in this calculation.

### SMD skeleton debug preview

`LoadSmdSkeletalModel` (`0x200170e0`) accepts version 1 `MModelInfo`
headers of 164 or 168 bytes. The shorter header selects 0x11c-byte
`MBones` records by integer quotient. The extended header first tries
0x124, then 0x144, requiring an exact multiple and matching count for
each. Only the extended path reads `MBoneEffectors` and `MNameEffectors`.
`BuildSmdModelFromSections` (`0x20016b80`) takes the root from the
`MChilds` slot indexed by `MModelInfo+0x9c`. The version-0x124 loader
(`0x20014a70`) reads child count/start at bone +0xc8/+0xca, copies the
matrix at +0xdc, and adds the vector at +0x40 to its decomposed translation.
The 0x144 variant uses +0xd8/+0xda and +0xfc. Both loaders copy three
vertex and three UV indices per face and resolve each material through
renderer slot `+0xf4` with type 5 for nonzero vertex counts and 4 otherwise.
They clear the bounds and radius above 8192 but retain the computed center.

`FinalizeSmdModelCoordinates` (`0x200161f0`) trims the model and animation
arrays, flips V, and remaps positions and normals to `(-z,-x,y)`. It
reorders the converted bounds, negates X and Z in the base rotation, and
rebuilds each bind matrix with translation followed by X, Z and Y rotations
using components 2, 1 and 0 respectively. It then writes the alias and
alias-group indices back to the bones.

`UpdateSmdBoneHierarchyTransforms` (`0x200186e0`) recursively traverses
child links. Runtime transform flag 8 enables translation, while the low
three bits select rotation order. Its hierarchy matrix stores the bone origin
at float indices 12–14. The debug visualization reconstructs an approximate
static hierarchy directly from source matrices, not the DLL's complete
decomposition and Euler rebuild; animation, overrides, and exact
coordinate conventions remain unverified. It rejects invalid, cyclic,
multiply-parented, disconnected, or over-64-bone hierarchies. Enable with
`SHINE_SMD_SKELETON=1`; only already-submitted SMD entities in the shipped
`players/` model directory are drawn as skeletons, and an unsupported hierarchy
falls back to the existing mesh. The skeleton omits the mesh preview's extra
-90-degree X rotation in response to a sideways-player runtime observation;
this adjustment still needs visual verification.

For player mesh preview, `LoadSmdBonesRecord144` (`0x20015150`) takes each
bone's vertex start/count from disk +0xdc/+0xde and its effector count/start
from +0x13c/+0x140. Ghidra records these in `SmdDiskBone144Partial`.
`BuildSmdSurfaceShadowBatch` (`0x20019420`) selects a bone using the signed
short at element +0x18. It copies the bone center to `0x205427c8`, the
center read by `DeformVerticesFromCenter`, and calls the skinning routine
unless bone flag `0x20` or `r_MotModelNoDeform` suppresses it. Bone fields
+0x24c and +0x230 supply the vertex and index count increments respectively.

`BuildSmdModelFromSections` transforms each bone's local vertex range with
its hierarchy matrix; the Rust preview applies the approximate static matrices
and renders the resulting mesh. It does **not** implement
`BuildSmdSkinnedBoneVertices` (`0x200194f0`), including joint-weight and
dependent-vertex adjustments, or animation. `ApplySmdMaterialSelections`
(`0x20014150`) uses the low five bits of entity +0x97 as a material index;
per-group bytes at +0x8c modify selections, and bits 0x40/0x80 modify visibility.
The preview applies the global selection only when all populated bones agree;
otherwise it uses the first common material, unlike the DLL's model-default
fallback. Per-group selection and visibility are not reproduced. Separate
per-material texture handles allow different instances of the same model to
use different common selections. Rigid transforms, lighting and texture selection are
approximations and the player mesh has not been runtime-verified.

#### Weapon rendering

`OccludeAndQueueSceneObjects` (`0x20047ca0`) submits model index at entity
+0x94; it does not categorically discard flag 0x800 as the old Rust preview
did. `SelectSmdLodAndQueueModel` (`0x2001b260`) gates that flag on `r_Hand`
(registered default `1`) and view flags bit 0; secondary view bit 2 suppresses
entities with flags 0x2800 in scene collection. The preview now draws flag
0x800 entities after world entities and clears depth once for this pass; that
depth choice and the omission of `r_Hand`/secondary-view controls are explicit
approximations, not recovered DLL behavior. The nine shipped `models/hands`
SMDs pass the static rigid hierarchy parser, but use unanimated poses and the
whole-mesh material fallback. This has not been visually verified.
The shipped hand SMS files assign `WeapFlash` to `Joint2`, except machinegun,
which assigns `Joint3`. The original `ApplySmdMaterialSelections`
(`0x20014150`) applies group selection bytes and `CullSmdBonesAndAssignFog`
(`0x20018e30`) skips bones with visibility bit 0x10. The preview cannot yet
render flash materials or reproduce stateful group visibility; it omits
triangles wholly owned by these known shipped flash bones, even during
firing. This avoids treating flash geometry as opaque gun geometry but does
not establish that the camera-relative weapon pose is correct.
The 2026-12-08 capture shows the camera-attached entity using
`pistol/pistol.smd`, not `hands/pistol.smd`: its origin equals the view origin,
and entity flags are `0x04000800`. That SMD has 51 bones. The Rust preview
previously treated it as a raw single mesh, leaving its bone-local vertex
groups unassembled at the camera. The shipped `weapon/weapon.smd` paths now
use the bounded rigid hierarchy preview as well; unsupported first-person
weapon hierarchies are not drawn as raw meshes. This is still a static
approximation, and camera-relative pose and materials need visual validation.

The renderer's SMD action interface is not purely visual.
`StartSmdAnimationActionWithFrameRanges` (`0x2001b430`, virtual slot +0x10,
`ret 0x2c`) returns a positive action-slot number on success and zero on
failure. `UpdateSmdActionsWithEventTiming` (`0x2001b560`) advances action
slots; `DispatchSmdActionFrameEvents` (`0x2001e860`) invokes per-frame event
function pointers, and `UpdateSmdAnimationActionSlots` (`0x2001f2f0`) invokes
completion function pointers. Earlier Rust slots returned zero and never
dispatched callbacks. The current bounded weapon-only implementation is
described below. `SHINE_TRACE_SMD_ACTIONS=1` logs bounded raw argument values.

The text and binary animation paths build the same runtime keys. In
`ParseSmdBoneKeyFrame` (`0x2001d000`), omitted components retain the
track's previous values. The effector number is ORed into the low byte of
the flags. `LoadSmaBoneKeyFrame` (`0x200200c0`) converts rotation to
`(-x, y, -z)` and translation to `(-z, -x, y) * scale`. Both reject an
already populated frame (`0x400`), but log at different levels. The track
loaders fill gaps with the preceding key and append a terminal key.
`LoadSmaAnimationSections` (`0x20020790`) releases the file handle before
processing its cached section pointers. Their lifetime needs runtime verification.

Forward and reverse playback dispatch events as they cross key times.
`UpdateSmdAnimationActionSlots` waits until every eligible slot has stepped
before calling completion handlers. It snapshots the slot before the callback
and sets `0x80000000` if any of the 64 bytes changed.

The trace from `captures/shine-rust.log` reaches these stubs repeatedly, with
non-null completion pointers. With the captured ShineEng.dll loaded at
0x10000000 and matching SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`,
the static strings at 0x10191168 and 0x1016d940 are `Pistol` and
`staying_legs`; the `Pistol` starts include frames 255..340 and callback
0x1011d160. These are observed calls, not proof which were triggered by the
user's fire/switch inputs: the trace cap was exhausted early.
Disassembly at `0x2001f481` shows completion called as cdecl with one owner
argument; reentrancy, slot semantics and timing still need implementation.

`LoadSmaAnimationAction` (`0x20020450`) consumes `MAActions` records of
0x28 bytes: 32-byte name and signed 16-bit count/start pairs for bone tracks
and parameters. `LoadSmaActionBoneTrack` uses six-byte bone-name/key
count/start records. `LoadSmaActionParameter` takes its type at +0x20 and
data offset at +0x24 from 0x48-byte records. The corresponding disk types are
recorded in Ghidra. `rendogl::sma` now validates these ranges and extracts
action names and `FrameTime` from shipped weapon SMA files; parsing alone does
not start actions, dispatch callbacks, or animate poses.

Further static inspection of RendOGL `0x200200c0` identifies the 32-byte disk
key: signed 16-bit frame at +0, flags at +4, three floats at +8 (rotation),
and three at +0x14 (translation). It converts rotation to `(-x,y,-z)` and
translation to `(-z,-x,y)*model_scale`. `0x20020260` fills absent per-frame
entries from the preceding populated key and appends a terminal key; this is
not ordinary interpolation of the sparse records. The Rust parser now retains
bounded named tracks and disk keys and implements that component conversion,
but does not yet fill tracks, evaluate the hierarchy, or bind them to rendered
weapon instances. The RendOGL Ghidra project contains `SmaDiskKeyFrame32`,
`SmaDiskBoneTrack6`, and `SmaDiskAction40` under `/ghidra-mcp`; the latter two
were already present. Earlier copies were also recorded in the ShineEng project
under `/cross-binary/RendOGL`, not applied to ShineEng memory.

`BlendSmdBoneKeyFrames` (`0x2001ddf0`) interpolates the two selected
fill-forward frame slots. Rotation deltas above 120 or below -120 degrees
are adjusted by 360 degrees, while translations are linearly interpolated.
The first unpopulated slots start at zero. The hierarchy adds the resulting
animated translation and rotation to each bone's base components; those fields
are now recorded at +0x12c and +0x138 in `OGLSmdBonePartial` in Ghidra.
The Rust `sample_track` implements the default sampling calculation only;
other blend modes are not implemented.

`UpdateAndQueueSmdModel` (`0x2001ac40`) calls
`BindSmdActionSlotsAndApplyPose` with the submitted entity's embedded state at
entity +0x19c. Its four slots begin at state +0x14 with stride 0x40; slot +0
is a one-based model action index, +4/+8 are frame indices, +0x0c flags,
and +0x3c is the blend mode. This is not necessarily the same pointer as the
independently updated weapon callback state. The Rust slot parser and
case-insensitive track-to-bone base-name binding are used by the experimental
draw path. The weapon action stub now publishes the one-based action index,
current and next frames, and interpolation times. These fields are still part
of an incomplete action-state implementation, not a fully faithful copy.

The Ghidra project now also contains `OGLSmdPoseSlot40`. The bounded Rust
`pose_matrices` helper implements the renderer-space translation and six
Euler orders in `UpdateSmdBoneHierarchyTransforms`. SMD loading now retains
decomposed rigid bind components; matrices with scale, shear or reflection
fall back. The first-person draw path attempts rigid animation only
when the submitted entity has one supported unblended slot, and otherwise
retains the static preview. The current action clock publishes times for
interpolation; skinning and multiple slots remain unsupported. The user
confirmed the earlier discrete rigid path worked on several weapons; the new
interpolated path needs in-game verification.

The existing runtime trace includes `staying_legs` starts with flags `0x1001`,
primary and loop ranges 0..41, slot 1, and null event/completion pointers. A
subsequent start in the same trace uses flags `0x41` and a completion callback;
its semantics are not implemented. Five available shipped player SMD/SMA pairs
bind and sample their staying, walking, and running leg tracks in tests.
By default, the Rust renderer loads player SMA data and
attempts a single-slot rigid pose for the observed callback-free looping shape
only. Replacing that slot with an unsupported start clears a Rust-owned loop
and falls back. This experimental path changes action-start responses, is not runtime
verified, and does not implement player callbacks, multiple slots, joint weights,
or the full player state machine. Set `SHINE_SMD_PLAYER_ANIMATION=0` to disable
it. The skeleton debug view remains static.

A subsequent user trace showed that `0x1001` loop accepted and then immediately
cleared by our rejection of a same-name `0x41` request. In
`OpenSmdAnimationAction` (`0x2001f4d0`), flag bit 1 rejects an already-active
same-action request before selecting or changing the slot. The experimental player
path now preserves its matching active loop on that duplicate request; it
still rejects unsupported starts. `BlendSmdBoneKeyFrames` forces its default
mode for the first active slot regardless of the stored blend mode, so the
player single-slot preview does not reject a slot merely for blend flags.
This fix and the path from copied player state to draw remain unverified
in-game; `SHINE_TRACE_SMD_ACTIONS=1` now logs bounded player pose fallbacks.

A later trace showed the same action state being used with a different model
object; a pointer-identity check therefore cleared the loop despite matching
action IDs. The opt-in duplicate check now compares the resolved action ID and
name in the current model, rather than requiring identical model pointers. It
also accepts the observed no-event `0x41` slot-1 transition, dispatching its
completion via the existing callback path; mode-7 timing is not reproduced,
so this is an approximation. The visible `kc_301f` model has no same-named
SMA and its `.txt` specifies `FileAnim = PlayerAnim`. Trace output now distinguishes missing
SMA, empty slots, and multiple slots. These changes remain unverified in-game.

The next user trace showed `lr300` reaching the animated draw path, while
`kc_301f` reported no SMA actions. The opt-in player path now resolves a
strict basename from `FileAnim` and, when its same-name SMA is absent, parses
the bounded action-only shared SMS dialect. `ParseSmdActionBoneTrack`
(`0x2001d420`) clears component scratch per bone; `ParseSmdBoneKeyFrame`
(`0x2001d000`) updates only components present in a key, so omitted components
inherit from the prior key in that bone. The parsed shared `staying_legs`
matches the corresponding shipped `lr300.sma` action in a test; other actions
can differ between those assets. A test binds the shared `walking_legs` to
`kc_301f` and produces distinct finite rigid poses. Neither the new shared-SMS
draw path nor visually correct player motion has yet been confirmed in-game.

The following user trace reached the rigid path for both `kc_301f` and `lr300`
but the user observed no motion. A captured slot-3 start with flags `0x241`
uses the `running_legs` string at ShineEng VA `0x1016d930`. The opt-in stub now
accepts that specific callback-driven, no-event transition and, when combined
with one base slot, temporarily previews the running track as the whole rigid
pose. This is a visual approximation, not the original mode-7 layer blend;
callback and mode-7 timing are not fully reproduced. Other multiple-slot
combinations still fall back.

RendOGL `RenderWorldFrame` copies the frame input into globals beginning at
`0x204be2f8`; `UpdateAndQueueSmdModel` passes `0x204be370` as the pose sample
time. Thus the original uses frame input +0x78, not the slot's last-saved
timestamp, for interpolation. The Rust preview now uses this scene time with
its existing bounded fraction; invalid times fall back to the slot timestamp.
With `SHINE_TRACE_SMD_ACTIONS=1`, sparse player pose samples report action and
frame progression. New behavior still requires runtime verification.

After the user observed players snapping backward during leg animation,
inspection of `UpdateAndQueueSmdModel` (`0x2001ac40`) confirms that, when
entity flags lack `0x800`, the original clears animated translation X and Y
on bone index 0 before building the hierarchy. The Rust world-entity rigid
path now does the same, retaining the root's base translation, animated Z,
and rotations. Entities with `0x800`, including the first-person weapon
path, retain all animated translation. A shipped `kc_301f`/`walking_legs` test
checks the per-vertex offset; this has not yet been visually verified. Other
causes of snapping, including approximate action transitions, remain possible.

ShineEng.dll's action descriptor at `0x10190de8` names `Pistol`, uses
frames 50..60, and points at the event table `0x10190dc8`: that table specifies
frame 51 and callback `0x1011d190`. The client firing-animation function
`ClientStartWeaponFireAnimation` (`0x10010dc0`) separately submits action
descriptors through renderer virtual slot +0x10. The relationship between
the recorded pistol descriptor and the gameplay firing path is not yet
verified. `rendogl::sma::ForwardClock` is a bounded forward
non-looping timing model with unit tests.
It does not reproduce reverse, loop, blend, action replacement, event callback
mutation or the DLL's complete boundary semantics. In particular it must not
be treated as a safe implementation of gameplay callback dispatch.

Further ShineEng disassembly (`0x1011d330..0x1011d41f`) links that pistol
descriptor to weapon state: after selecting the current weapon it starts
descriptor `0x10190d50`; in state 1 it tests action-state +0x20 bit 0x800.
When that bit is set and weapon state +0x3f0 bit 0 is set, it transitions
to state 3 and starts the firing descriptor `0x10190de8`. The event callback
at frame 51 is therefore on the firing path, although the full effects of
`0x1011d190` still require analysis. The former Rust action stub never set
this animation state. `parse_frame_events` validates copied 16-byte event
records and their negative-frame sentinel without invoking pointers itself.

Experimental integration: shipped first-person weapon models now load SMA
action metadata, set engine-visible action slots for bounded forward actions,
advance frames, and invoke supplied event and completion callbacks. Event
tables are copied with `ReadProcessMemory`, bounded and validated; callback
replacement is checked by generation. Resource clearing discards action
state. This is not equivalent to the DLL: movement
callbacks, bone animation, blending, full slot selection, speed changes and
exact looping/timing remain unsupported or approximated. It has not been
runtime-verified; shooting and switching must not be reported as fixed until
tested in game.

Static inspection of the selected renderer's SMD vtable at `0x2008fbf4` and
`0x2008fbf8` distinguishes update slots `+0x14` and `+0x18`: both dispatch
events, but only `+0x18` enables writing elapsed action time to owner `+0x390`
before the event callback. The Rust-owned vtable now preserves this distinction.
The portable test checks the timing policy, not the Windows ABI, callback
reentrancy, or in-game behavior; the original uses a global mode, whereas the
bridge keeps the mode local to each update.

`SaveSmdActionSlotState` (`0x2001fd00`) also recomputes state `+4` from all
four slot IDs and flags, supplies default flag `0x08000000` where no layer
bits are set, and returns the count of occupied, active slots. The bridge now
performs this portion after callbacks, using the then-published slots.
Synthetic tests cover aggregation and subsequent transient high-bit clearing
for occupied slots. Track serialization is not implemented; DLL-oracle and
reentrant callback equivalence remain unverified.

`StartSmdAnimationActionWithFrameRanges` (`0x2001b430`) treats a negative
secondary start as absent, but uses the primary frame range as the loop range
when flag `4` is set. The Rust action bridge now supports this behavior for
the conventional `-1` sentinel and bounded 16-bit frame numbers, including
descending ranges. Other negative values remain rejected and exact loop
timing is not implemented. Synthetic tests only.

The open routine (`0x2001f4d0`) clears slot flag `0x10000000` before
starting, and `0x2001b4eb`–`0x2001b4ef` sets `0x20000000` when the
clamped primary start exceeds its end. The bridge now publishes these flag
semantics for its accepted 16-bit ranges, comparing clamped inputs when the
root-track limit can be recovered.
An incoming direction bit is preserved even for an ascending range, as in
the inspected instructions. Runtime equivalence remains unverified.

The start routine also writes secondary frame values to slot `+0x18` and
`+0x1c` (`0x2001b4fd`, `0x2001b50b`), even when the loop is disabled.
The bridge publishes the resolved implicit range or the supplied secondary
values. These fields are clamped when the root-track limit is available;
portable tests exercise range resolution, not the Windows writes.

The start routine reads the key count of the runtime track bound to bone index
zero as its signed upper limit. The track loader expands through its highest
key frame and appends one terminal record, giving `max_frame + 2` for a
nonempty track. The bridge applies that limit only when all track bindings are
unambiguous and the root track is nonempty; otherwise it leaves values
unclamped. Synthetic tests cover this derivation and negative sentinels, not
DLL execution or the missing/ambiguous-track cases in the original.

Both `AdvanceSmdActionForward` (`0x2001eb20`) and
`AdvanceSmdActionReverse` (`0x2001ef10`) copy the secondary range into the
primary range when looping. The bridge now publishes that change when its
approximate clock rolls over. Its timing, callback ordering, blend-specific
branches and runtime behavior are not established by this change.

The subsequent action trace showed a firing action tracked at frame 50, then
the same state updated with zero tracked actions on the next frame. The Rust
render-queue reset erroneously cleared the weapon-action map every frame.
Action cleanup now occurs on resource teardown instead. This fixes that
identified lifetime bug; firing and switching still need in-game verification.

The next runtime test confirmed shots register but hit the unimplemented model
virtual `+0x4c` after a firing event. The original SMD vtable entry
`0x2001c500` takes one bone index and returns the associated group's integer
at `+0x50`, or `-1` for an invalid index or missing group. ShineEng calls it
at `0x1011b5b7`. Rust now returns `-1` as an unavailable-group fallback;
actual group lookup and its gameplay consequences remain unimplemented.

The SMG action descriptors at `0x10190808` and `0x10190830` use descending
frame ranges 88..58 and 100..88. The earlier Rust implementation rejected
these ranges. Its bounded action clock now traverses descending frames and
dispatches crossed-frame events in playback order; exact original timing and
loop behavior remain unverified. In-game SMG firing and switching back still
require verification.

The shipped `Rocket` effector in `Data/Effectors/EQU.ses` specifies
`Material = RocketFly`. Rejecting that directive aborted the renderer during
rocket firing. The parser now retains the material name and loads its layer,
but does not implement the material's behavior. The launcher mesh was loaded
and submitted in the reported run; its rigid static bounds extend from
z=-21.50 to -8.49 relative to the camera. Whether that pose is responsible
for its invisibility is unverified; animated poses remain unsupported. The
first-person rigid launcher preview now applies a bounded display-only vertical
offset based on its static bounds. This is a visibility approximation, not a
recovered animation transform; world instances and model bounds are unchanged.

`UpdateAndQueueSmdModel` (`0x2001ac40`) separately handles attachments when
entity flags include 0x1000: entity +0x3b2 indexes the parent bone and +0x3b3
selects the attached model registry entry. It uses that bone's runtime matrix
as the attached model transform; a `WeapFlash` group is adjusted based on
flag 0x4000. The Rust renderer has a bounded preview attachment path for loaded
rigid `models/hands/` meshes on supported animated or rigid static player poses,
using the same bone transforms as the body. The static matrix conversion is
tested against shipped body vertices, not against the original renderer.
Known shipped flash-bone faces are omitted when `0x4000` is clear, and included
when set, but the original flash effect and per-bone materials are not modeled.
Attachment orientation and whole-mesh materials have not been visually verified.
The SMD vtable `+0x5c` entry
(`0x2001b8c0`) looks up named bone aliases, and ShineEng
`ClientUpdateWeaponAttachmentState` (`0x1000fde0`) requests `Weapon`.
Rust now loads bounded `FileAlias` SMS mappings for player models and resolves
the requested name against their skeleton; group aliases and malformed or
ambiguous mappings remain unsupported. The extracted Ron model's `Weapon` ->
`R_wrist` mapping is covered by a portable asset test. This lookup alone does
does not itself draw a weapon and has not been verified through the Win32 vtable in-game.

### Procedural trees

The tree script parser (`0x200233a0`) looks up `EfBark` and `EfLeaves` in
effector groups 9 and 8. `Character` selects an integer number of random-tree
replacements (`0x20023140`); `LeafSize` sets the leaf half-width
(`0x20023040`). `TreeDepth` clamps the recursion limit to 10–64, while `Depth`
sets the weight cutoff through `0.49 * (1 - depth)^4 + 0.01`. Even a single
numeric bound consumes a call to `rand()`. A positive replacement count
leaves the rebuild flag set when `RebuildProceduralBranchGeometry`
(`0x20022ad0`) finishes.

The root (`0x20020c00`) and recursive builder (`0x20020db0`) operate on
`OGLMeshBranch` nodes. Each owns two index rings and up to two children.
The branch emits its strip and connects the second child before the first.
The root adds a wider base ring. `AppendProceduralMeshVertex` (`0x20021d10`)
scales only the position and returns its index before the append. A terminal
branch emits one quad in the local YZ plane (`0x200221c0`), with a normal
along transformed X. The quad batch counter (`0x20022620`) charges four
indices per **position**. Drawing uses the separate quad count.

`RenderTreeElement` (`0x200231e0`) checks `r_Trees` and translates the
bounding sphere by the first argument's origin. Only an intersecting sphere
requires the translated box test. A visible tree consumes one scene entity
index and queues the leaves before the bark, using that same index in both
sort keys. `AllocateRenderObjectWithEffector` (`0x20023e60`) is shared with
terrain. Its standalone object occupies 1,024 bytes; the SMD scene pool adds
per-entry fields beyond this prefix.

These are static findings. `build_procedural_tree` in
`src/frontend/map_view/types/effects.rs` uses a different depth limit and
crossed leaf quads. Visual parity remains unverified.

### Terrain and flare

`LoadAndSmoothTerrainMaps` (`0x200244f0`) returns zero if either map loader
fails. It clears the height-map border and averages each interior 3×3
neighborhood in place, first in ascending row and column order, then in
descending order. Each pass reads earlier writes. On success the reverse
loop exits with a negative row counter in EAX and the epilogue preserves
it. The caller treats this as success. The VC6 reconstruction deliberately
keeps that fallthrough (warning C4715); portable code should return success
explicitly.

The original `AlphaGen VertDecay` stage dispatch at `0x2004a8bd` calls
the callback table entry initialized from `0x200ab3a4` (`0x200430e0`).
Static x86 analysis shows the callback finding the maximum batch vertex
position component at +8, then writing alpha as
`bottom + (top - bottom) * clamp(1 - (maximum - z) / height, 0, 1)`.
The layer compiler scales the first two script floats by 255 into bytes and
stores the third value as a signed 16-bit integer. ShineNative groups connected
surfaces of the same effector and mover to estimate the batch maximum; grouping, coordinate
provenance, x87 rounding, zero-height behavior and runtime equivalence remain
unverified. The game scripts supply `(0.1 0 1)` and `(0.12 0 1)` for
`lightflowN01`–`N05`.
In `Enter.SLV`, the fluorescent lightflow bottom faces are at Z=-24 and their
connected tops are at Z=156. Treating the bottom as its own batch incorrectly
makes that entire square visible; the connected-surface estimate fades it out.

`EffectorCompileScript` (`0x2003f230`) separately allocates a 0x40-byte
light-flare render element at effector +0x110; `ParseLightFlareParameters`
(`0x2002c180`) resolves its flare effector at +0x18 and writes style, scale,
fixed color and other fields. Ghidra records `OGLLightFlareElementPartial`
and the polymorphic effector field. The preview recognizes a limited
fixed-color flare block and optional `SurfLight` metadata, but draws only its
otherwise-supported wall layers; it logs the omitted flare and does not
reproduce the effect or surface-light generation.

`EmitLightFlareInstance` (`0x2002ba80`) attaches a 420-byte flare instance
to a separate 1,024-byte scene object with render flag `0x80`. The disk
surface supplies the origin, normal, RGB and two style indices. The
destination style becomes the secondary style only if it is at least 128
and effector flag `0x20` is clear. In that case the engine copies the
source style when the indices differ. Each of eight views starts with
frame `-1` and zero visibility and transition time.

`QueueDepthTestedSpriteIfVisible` (`0x2002bc20`) checks `r_Coronas`,
renderer feature `0x4000000`, clip coordinates and viewport bounds.
A frame gap resets visibility for that view. It returns one for a skipped
sprite and zero after adding the scene entity and render key. These are
static observations; the VC6 build matches emission and the two depth
helpers, while the queue's floating-point instructions still differ.

`PrepareBlendedPolygonRenderElement` (`0x20030380`, `CREPolyBlend` vtable
offset `+4`) requires a current draw entity. It counts the element before
`ComputeSpritePositionAndColor` can reject it. Each orientation emits four
vertices and six indices. Reaching either buffer limit exactly also flushes
the batch, which restarts with the current effector and fog volume. The
statistics use final minus entry batch counts, so a flush can produce a
negative contribution.

`OGLTerrainSectorPartial` has display-list names at +0x68 and +0x6c, not
pointers: `DeleteTerrainSectorDisplayLists` at `0x20078280` deletes and clears
both. The earlier smaller `OGLTerrainSectorDisplayListsPartial` is an
overlapping view; the cleanup function now uses the fuller sector type.

`DrawTerrainChunkGridWithHeightAlpha` (`0x20077f10`, called at `0x20078468`)
draws triangle strips from pairs of rows in the sector's 33×33 height array.
The alpha lookup uses the radial distance table at terrain +0x10e8. The
column minus the float at +0x1070 selects the table row; the grid row minus
the float at +0x1074 selects the column. For the second vertex the routine
adds the grid step before truncating the column. Out-of-range samples use
`width / 2 + height / 2` with integer division. The call to `glColor4f`
passes white with alpha `16.0f - distance * flHeight_alpha_scale`.

`OGLSystemFlareEntryPartial` has stride 0x2c. `0x20071d40` writes a computed
three-float position at +0x1c and a scale-derived half-size at +0x28 before
drawing. These are represented by `OGLSystemFlareDrawCache`; coordinate-space
details and x87-derived math are not runtime verified.

#### Terrain sector collision follow-up

`BuildTerrainSectorCollisionPlanes` (`0x20026f80`) samples the 33×33 sector
height grid at step 8 when `lod_error[1] <= 5`, otherwise step 4. For each
coarse cell it emits one four-edge face when the fourth point is within 0.1 of
the first triangle's plane; otherwise it emits two three-edge faces. Mesh bounds
expand sector bounds by one unit. Both face and plane arrays are owned by the
sector's collision mesh and released by `DestructTerrainSector` (`0x20024900`).

`FindOrAddTerrainCollisionPlane` (`0x20027630`) reuses the first same-facing
plane whose three supplied sample distances lie in [-0.1, +0.1]. New records
contain a 3-bit negative-normal-component mask and a normal-table index.
Assembly in both trace paths confirms the mask is an integer support-vector
index, despite a misleading float interpretation in the decompiler. The
noncached trace clips an interval against the face and its edge planes using
`ClipTraceIntervalAgainstPlane` (`0x20027be0`), with an observed 0.125
distance bias; the cached path uses per-plane intersection scratch arrays.

`TraceTerrainSectorPlanesCached` (`0x20027920`) reserves two 0x2000-byte
scratch regions, each holding 2048 four-byte values, and does not visibly
check the plane count against that capacity. This is a static local bound, not
proof that a normally generated sector can exceed it. The triangle-plane
helper returns -1 for a zero-length normal, and the builder may pass that index
to its edge-plane helper without a local negative-index check. Degenerate input
reachability and all runtime consequences remain unverified.

#### Terrain overlap and player movement

`OGLTerrain::TestAgainstTerrainSectors` (`0x20028680`, vtable +0x44) clips
the point against six planes, then checks nearby sectors. It rejects a
non-overlapping box and classifies each mesh plane using the box support
offset selected by the plane's sign mask. A candidate face must intersect
the box and have no edge plane with the box wholly in front of it.

- If either output pointer is null, the first qualifying face returns 1.
- With both pointers present, it searches for the largest nonpositive
  depth (`signed distance - absolute support projection`). It accepts only
  depths greater than -32 and replaces a prior contact only on strict
  improvement. It writes the shared plane at `0x20214560` and the depth,
  continues scanning sectors, and returns 0. Depth zero qualifies here.

`ShineEng.dll` calls slot +0x44 at `0x1012a59b` in
`WorldTestLeafBrushesAndCollisionObjects`, passing the addresses of the
best plane (`0x103a9964`) and depth (`0x103a9960`). A nonzero return marks
the trace solid. `TryStepUpPlayerMove` resets the pair to null and 1 before
the standing check (`0x1012313b`). With a plane and a **negative** depth,
it can adjust the player origin by `normal * -depth` (`0x1012319a`–`0x10123221`)
even when the standing check returned false.

From `decomp/`, `python3 scripts/probe_terrain_contact.py` (Python Unicorn 2)
exercises the original code with a synthetic single-sector leaf, modeling
the imported `_ftol` only for zero sector coordinates. A depth of -2 reached
the engine outputs with `allSolid = startSolid = 0` and fraction 1. This
checks the leaf caller and terrain routine in isolation. The movement
interpretation is from disassembly; the probe does not run a map or a player.

`InitializeTerrainSectorFromHeightMap` (`0x200251a0`) also appends 0x10-byte
auxiliary records for selected nonzero cell IDs. The new
`OGLTerrainSectorSampleAuxPartial` captures height, row, column, and the two
observed byte values; their complete meaning and initialization of the other
two bytes remain unresolved.

### Image and texture objects: follow-up

`LoadImageFromMemoryByFormatProbe` (`0x20086790`) tries PNG, GIF, DDS,
BMP, PCX, JPEG, Targa and TIFF, in that order. A null result or status 3
advances the probe; another nonzero status ends the search and discards
the image. Each base constructor resets the status. `SetImageLoaderStatus`
(`0x20086680`) clears the first byte of the message buffer even after
copying a message. The TIFF constructor (`0x200886e0`) reopens the path
saved by `LoadImageFromFilePath`, ignoring the memory input.

The matching C++ in `decomp/src/RendOGL/` preserves several format quirks
seen in the instructions. The BMP probe (`0x20089a40`) checks a byte-swapped
header size and sets status 3 even after calling the decoder.
`DecodeBmpImageData` (`0x200895f0`) allocates image buffers before
testing the depth. It sign-extends the 16-bit field at file offset 28,
reverses all four bytes and compares the low word with 8, 24 or 32.
That word can only be `0x0000` or `0xffff`, so none of the pixel loops
is reachable through those tests. If allocation returns normally and
the header reads succeed, the decoder reports “Unknown BMP image format”.
The DDS
uncompressed path copies four bytes per pixel even for the RGB24 case.
`ReadTargaPixel` (`0x20088e70`) resets alpha to 255 before testing for a
repeated RLE pixel. The PNG callback (`0x2008ac20`) advances its input
pointer and subtracts the number of bytes read from the count at `+0x30`.
`ConstructPngImageFromMemory` (`0x2008a8d0`) requests libpng version `0.99`,
expands palette and transparency data, applies display gamma 2.2 when
`gAMA` is present and requests a zero filler byte for input without an
alpha channel. The constructor checks a second info allocation but never
passes it to `png_read_end` or `png_destroy_read_struct`. A row size other
than `4 * width` goes to status 2 without freeing the row pointer array.
The second `setjmp` error path does free that array.
These are static findings; no image files were decoded for this comparison.

The separate compressed texture path (`0x20059a10`) synthesizes a DDS
header and supplies a shared cursor to `DecodeDdsFromSharedMemory`
(`0x200824b0`). The latter returns the decoded buffer and writes dimensions,
channels, mip count and row pitch only on success. `BuildDxtColorPalette`
(`0x200833c0`) expands RGB565 and branches on endpoint order.
`BuildDxtInterpolatedAlphaPalette` (`0x20083520`) stores zero for alpha zero
and sets the low 24 bits for each nonzero alpha. The two interpolation
branches use integer rounding offsets of 3 and 2 before division by 7 and 5.

Static inspection of `ConstructDdsImageFromMemory` (`0x20089b10`),
`ConvertImageToTexturePayload` (`0x2007f510`), and
`DestructImageBase` (`0x20086550`) shows that `OGLImage` is
format-dependent:

| Offset | Observed use |
|---|---|
| 0x0c | Bit depth in selected decoded formats; compressed byte length for DDS formats 9, 10, 11. |
| 0x14 | Palette transparency index in indexed conversion; DDS mip count for compressed formats, defaulting to 1. |
| 0x18 | Owned decoded four-byte pixel allocation on relevant paths. |
| 0x1c | Owned indexed pixel bytes or, for compressed DDS, the compressed payload. |
| 0x20 | Owned hash table: 0x8000 pointer buckets, whose linked nodes and table are released at `0x20086620`. |
| 0x28 | Owned palette; indexed conversion reads 256 RGB triples. |

These are not interchangeable fields in a format-independent Rust struct.
The value at +0x10, all format-specific invariants, allocation-failure behavior,
and decoder channel ordering remain to be established. In particular, names of
the reused fields are historical and their comments describe the alternative uses.

`FindOrAllocateTextureInfo` (`0x2007d230`) allocates 0xe4 bytes for
`OGLTextureInfoPartial`. `CreateTextureFromImageObject` (`0x2007f9e0`) writes
image dimensions at +0x98/+0x9c, average color at +0xa0 through +0xa8, and
converter payload format at +0xac. The converter uses integer division for the
averages before conversion to float; the caller scales the results. Other
creation paths and interpretation of the duplicate dimensions at +0x90/+0x94
remain to be checked. The range is represented as `OGLTextureImageMetrics`.
The texture at +0xc0 links to the next numbered sequence frame
(`0x2003f840`); neighboring words remain unknown. `0x2007c2d0` frees owned
buffers at +0xcc, +0xd0, +0xd8, +0xdc, and +0xe0 for active entries, but
retains registry objects for reuse.

Assembly at `0x2003fa83`–`0x2003faf9` confirms the numbered-sequence loader
unconditionally writes zero through `last_frame + 0xc0` after its loop.
`last_frame` starts at zero, so a first-load failure or a loop that never runs
reaches a store at address 0xc0; actual input reachability and runtime effects
remain untested.

`ParseEffectorTextureSequence` (`0x2003ca40`) passes the render layer to
the numbered loader. Its single-map branch reloads that layer's address at
`0x2003cd32` and uses it as the frame count. `LoadWildcardTextureSequence`
(`0x2003fb20`) maps `ModelsPath` and `TexturesPath` to factory slots
`+0x10` and `+0x14` respectively. It links successful images in enumeration
order, with no explicit final link store or `_findclose` in this routine.

### SPCK resource archive records and cache

`OpenResourceFile` (`0x200851b0`) reads a 0x14-byte header and follows
absolute offsets to 0x58-byte directory records. The new
`OGLResourceDiskEntryPartial` explicitly separates this disk layout from the
0x60-byte runtime `OGLResourceEntryPartial`:

| Disk offset | Runtime offset | Observed use |
|---|---|---|
| 0x00 | 0x00 | Name, 64-byte disk region; copied as a NUL-terminated string. |
| 0x40 | 0x40 | Stored payload size. |
| 0x44 | 0x48 | Absolute payload file offset. |
| 0x48 | — | Next directory record offset; a negative value ends traversal. |
| 0x4c | — | Read but not copied by this loader; meaning unknown. |
| 0x50 | 0x50 | Copied word; meaning unknown. |
| 0x54 | 0x54 | Compression selector: zero is direct, 2 invokes LZSS. |

The loader allocates `entry_count * 0x60`, then checks the actual traversed
count only after following the chain; malformed directory bounds and cycle
behavior remain untested. Runtime +0x44 starts at zero and is set after a
load; `GetResourceEntryLength` falls back to stored size while it remains zero.
For nonzero compression, the read path consumes a four-byte decoded-size
prefix. Assembly `0x200857f5`–`0x20085806` confirms that this prefix is stored
as loaded size and returned: Ghidra's `unaff_retaddr` there is a decompilation
artifact. Only selector 2 calls the LZSS function in the inspected path; behavior
for other nonzero selectors needs investigation.

There are eight shared 0x420-byte cache slots. `ConstructResourceFileHandle`
(`0x20084ee0`) reuses a matching path or chooses an unpinned slot by its
timestamp; slot flag bit 0 is set on construction and cleared by
`ReleaseResourceFileHandle` (`0x20085020`), which also resets all entry cursors.
This is an observed bit, not a reference count. Flag bit 1 indicates an open
file. `CloseResourceFileCacheEntry` (`0x20085510`) frees cached entry buffers,
the entry array, and the open `FILE`, then clears the slot. Ownership when
multiple handles name the same slot and failure-path cleanup need further
investigation. No archive runtime tests were run in this pass.

### BSP visibility records

`TestCurveBoundsVisibility` (`0x20029b40`) returns one for a rejected curve.
Only a sphere result of one triggers the transformed box test. The two
curve queue paths inline that test. The world-model path (`0x200322d0`)
uses the same two tests and reads the effector and fog index from its
surface argument. Its dynamic-light slot forwards the surface alone.
Faces use an eight-unit plane tolerance, and an active sun flare with
effector render flag `0x200` updates the global direction from the face
center. Faces and curves call `QueueLightmapIfStylesChanged` through
the lightmap manager when the surface has styles.

`CullAndQueueInlineBrushModel` (`0x2000c160`) treats a unit diagonal as
unrotated; otherwise it expands the entity origin by the model radius.
With curves disabled, encountering a curve ends the entire brush walk.
Face and curve lighting read separate masks at `+0x10` and `+0x6c`.
Entity render flag `0x200` omits the entity index and shadow pass unless
the effector's sort order is one. Shadow submission also requires
`r_Shadows` and at least five stencil bits. These are static observations;
the inline brush routine still differs in the VC6 build.

`LoadBspNodes` (`0x20011ed0`) builds 0x3c-byte runtime nodes from 0x24-byte
source records; `LoadBspLeaves` (`0x20011ba0`) builds 0x44-byte leaves from
0x30-byte source records. Both runtime types share +0x04 primary and +0x08
alternate visibility stamps, bounds at +0x0c/+0x18, and parent at +0x24.
The C++ traversal view overlays the node's child pointers and saved indices
with the leaf's area, face list and brush range. The loader reserves six
extra nodes and seven extra leaves. It builds the area array and square
connection matrix after finding the largest area index.

`LoadBspLeafFaces` (`0x200119f0`) checks the upper bound against the
surface array count and resolves each index to a 52-byte surface record.
`LoadBspVisibility` (`0x20011af0`) copies the resource and converts the
cluster count and both offsets per cluster. An empty resource clears
only the data pointer at `+0x21c`; the header pointer at `+0x220` is
untouched.

`UpdateBspPotentialVisibility` (`0x20048720`) confirms that leaf +0x28 is a
cluster PVS bit index and +0x2c is an area-mask bit index on the primary path.
It propagates stamps up the parent chain. The alternate PVS path writes +0x08,
but assembly at `0x20048824` and `0x20048858` confirms that the alternate
no-PVS fallback writes its counter to +0x04 instead; alternate traversal
(`0x20048570`) compares +0x08. The code mismatch is static evidence, not proof
of a user-visible defect; reachability and runtime effects remain unverified.

`OccludeBspWorld` (`0x200489f0`) caps the light count at 32 before optionally
adding a detail light at the view origin. The initial mask uses an x86 shift
by CL followed by a decrement: counts 32 and 33 produce masks 0 and 1.
`TraverseVisibleBspWithDynamicLights` (`0x20048180`) splits that mask using
signed distance to each node plane. All three traversal paths visit the front
child recursively, then iterate down the back child. They drop frustum planes
that fully contain the current bounds from subsequent tests.

`ClassifyTransformedBoundsAgainstFrustum` (`0x20048fd0`) transforms eight
corners, then tests four planes. Its inside and outside flags persist across
planes. Only the first plane can return 2 for complete rejection: once any
corner passes, later planes can only mark the box as clipped (1). The
function returns 0 if all corners pass and 1 when `r_NoCull` is enabled.

#### BSP disk, brush, texture and fog records

The Ghidra database now has separate, still-partial disk views for planes
(0x14), nodes (0x24), leaves (0x30), brushes (0x0c), brush sides (0x08),
submodels (0x38), fog (0x48), and version 50/51 texture info (0x4c/0x68).
The texture-name region sizes are inferred from the +0x28 name offset and
record strides, not from a verified independent string-length contract.
These are not interchangeable with runtime structures.

`LoadBspPlanes` (`0x2000ffb0`) converts four floats and the disk type into
runtime planes, derives sign bits and a normal-table index, and allocates 12
additional runtime records. `LoadBspNodes` (`0x20011ed0`) maps nonnegative
child indices to nodes and negative values to leaf index `-1-index`, retaining
the indices and linking borrowed child pointers. `FindBspLeafContainingPoint`
(`0x20013030`) chooses child 0 when `dot(normal, point) - distance > 0`,
otherwise child 1.

The 0x0c disk brush is reordered into a 0x10 runtime record by
`LoadBspBrushes` (`0x20012130`): disk +0 becomes runtime +4, disk +8 becomes
runtime +0, and only the low byte of converted disk +4 is stored at runtime
+8. The fog loader uses the first of those words as a brush-side base index.
Brush-side plane and texture pointers borrow model-owned arrays; negative
texture indices select a global fallback. The 0x30 runtime texture-info record
owns its duplicated name at +0x28, freed by `DestructBspModel` before the
array. The two disk texture-info variants and runtime texture info remain
separate annotated types.

`LoadBspSubmodels` (`0x200123b0`) expands each source minimum by -1 and maximum
by +1. It computes a radius from the greatest absolute expanded coordinate on
each axis; it does not subtract the source origin. Disk +0x24/+0x28/+0x2c
become runtime +0x28/+0x30/+0x34; source +0x30/+0x34 are not read on this
inspected path. Meaning of those words and of the source-origin vector remains
incomplete.

`LoadBspFogVolumes` (`0x2000f870`) allocates 0x64-byte runtime fog entries,
with an additional first entry, and derives bounds from six consecutive brush
side plane distances. The new disk/runtime fog views preserve this distinction.
The loader visibly checks the starting side index but not the full six-element
range; negative indices, error-callback behavior, malformed files, and runtime
effects remain unverified. No BSP runtime tests were run in this pass.

### Collision grids and image resizing

`TransposePatchCollisionGrid` (`0x20032b60`) handles rectangular grids by
swapping the common square and copying the excess strip into the transposed
region. Both wrap flags follow their dimensions. The scratch grid keeps a
fixed stride of 129 three-float points even when the working width shrinks.
Subdivision compares the linear and quadratic midpoints against a 16-unit
threshold; inserting two rows retries the same span. Coincidence testing
checks each component against ±0.1.

`ResizeFourChannelImageWithIPL` (`0x20035f70`) takes the destination first.
It wraps the two borrowed pixel buffers in four-channel, eight-bit headers,
passes width and height ratios to `iplResize`, then releases both headers.
`ResampleTextureRgba` (`0x20059300`) selects this path for resampling mode
zero and CPU flag 1. Its software fallback writes four output pixels per
iteration. The weighted path uses five arrays sized by the maximum texture
size.

### Particle records and movement

`InitializeParticleSprayPools` (`0x2002c7d0`) allocates primary and optional
secondary pools with 0xdc-byte records and explicitly constructs eight
12-byte vectors at particle +0x14. These are history slots: motion and
collision consume the first, and the renderer can use a configured trail
index. Spawn
(`0x2002d4a0`) transfers a record from a pool free list to an active doubly
linked list; particle +0xd0 selects the primary or secondary pool when it is
returned (`0x2002ccb0`). The pool allocations are freed by the spray destructor
(`0x2002c540`).

Each `OGLParticleMotionConfig` occupies 0x120 bytes. It captures lifetime and
color inputs, per-update velocity increment, four 0x1c-byte movement stages at
+0x74, their count at +0xe4, axis inputs, size inputs, trail index and a
life-dependent x/y scale. The prefix also contains yaw, pitch and speed with
variation at +0x00–0x17, and script `SegmOffs`/`SegmsMax` at +0x110/+0x114.
Each movement stage contains the existing 0x18-byte
`OGLEffectorWaveform` at +4; this is supported by all three movement
parsers (`0x2002e860`, `0x2002e910`, `0x2002e9c0`).

`ApplyParticleMovementStages` (`0x2002d380`) uses the global-time waveform for
wave displacement and whirl rotation; squeeze evaluates at remaining/initial
lifetime. Its x87 instructions at `0x2002d3d3`–`0x2002d3f1` and common store
at `0x2002d472` scale x and y, temporarily store scaled z, then restore the
original z. `AdvanceParticleMotion` copies current RGBA to +0xb0 before
adding the delta. `RenderParticlePointsOrLines` (`0x20076f50`) pairs this
previous color with history slot zero and the updated color with the current
position. These observations come from static analysis.

The script token `StackSize` writes a signed integer to configuration +0x118
without a local range clamp (`0x2002f102`–`0x2002f111`); parser default is 1.
On the ordinary spawn and rendering paths, index `n` addresses the vector at
particle `+0x08 + 12*n`: zero is the origin and 1–8 are the eight history
vectors. Assembly in `AdvanceParticleMotion` (`0x2002d077`–`0x2002d0a6`)
shifts through that same indexed range, with mode 4 bypassing this shift.
For `n=9` the selected vector is the separate position at +0x74, not history;
larger values reach further fields or memory beyond the particle. Negative
indices can cause the rendering path to read before the origin. These are
static address calculations, not a confirmed valid-input range or a
runtime-confirmed defect; actual scripts, other modes and malformed input
remain to be checked.

`OGLParticleSpray` describes the enclosing 0x2c4-byte runtime
allocation (`0x2002f640`). It contains stage prefixes at object +0x18 and
+0x188, start-position vectors at +0x138/+0x144, active-list head at +0x150,
pool capacities/counts at +0x154–0x160, collision mode and plane parameters at
+0x16c–0x187, and owned pool allocations and their free-list heads at
+0x2b0–0x2bf. `0x2002c7d0` initializes those pools and `0x2002c540` frees
the allocation bases; free-list pointers are not separately owned. The clone
constructor (`0x2002c5b0`) allocates fresh pools, copies 0x298 bytes of
configuration from +0x18, and resets its active-list head. The copy includes
both active counters. Pool initialization writes the primary tail link even
when capacity is zero. The parser maps stage modes to Points=0, Lines=1,
PolySegs=2, Polygons=3, Beam=4 (`OGLParticleRenderMode`).

Follow-up assembly of `UpdateParticleSprayOncePerFrame` (`0x2002dc90`) identifies
object +0x2c0 as the last-update frame stamp. It compares and writes this stamp
before checking the separate configuration argument for null. Config-relative
+0x14c/+0x150 (object +0x164/+0x168 when based at +0x18) are script `Emits`
and `VarEmits`: the update computes `Emits + ftol((rand()-0x3fff) * constant *
VarEmits)` spawn attempts. A negative spray duration applies an additional
entity-counter cap. Exact x87/`ftol` behavior remains untested.

Spawn assembly (`0x2002db5e`–`0x2002dbf4`) resolves the previously unclear
color-delta data flow: it clamps the randomized target RGBA and writes
`(target - clamped initial RGBA) / initial_life` to particle +0xc0 using the
four-component helpers. The divide helper uses a reciprocal and has no local
zero-life check. This conclusion is static; helper signatures, exceptional
floating-point behavior and zero-life reachability still require runtime tests.

### Waveforms, deformation, and texture-coordinate layers

`ParseEffectorWaveform` (`0x20039a10`) maps kind 0 to invalid and 1–7 to
Sin, Square, Triangle, SawTooth, inverse SawTooth, Hill and inverse Hill.
The mapping is now an `OGLWaveformKind` enum. Global-time evaluation
(`0x20041e30`) uses 1024-entry tables, amplitude and base; exact x87 table-index
conversion and explicit-input clamp behavior still require verification.

Each 0x20-byte `OGLVertexWaveDeformPartial` begins with a deformation dispatch
tag, followed at +4 by a 0x18-byte waveform layout and at +0x1c by a spatial
scale. The parser (`0x20039bf0`) writes the reciprocal of the script divisor;
zero sets 100 and logs an error. `0x200432f0` applies the varying wave along
normals using the vertex coordinate sum. Not every waveform kind is accepted
by that deformation implementation, and x87 behavior remains to be tested.

**`NoDeformEdges` (`EF_NO_DEFORM_EDGES = 0x8000`) stale-buffer UB in OG:**
`AllocateBspFaceVertexAuxiliaryArrays` (`0x20012c20`) allocates a zeroed
per-vertex `pVertex_aux_array` at `+0x3c` on type-1 faces whose effector sets
`0x8000`, but `EmitFaceRenderElementBatch` (`0x200314f0`) only copies the
3-float plane normal (`+0x18..+0x20`) into
`g_pBatch_vertex_buffer_base[i][0..2]` and never writes slot `[3]` (`+0x0c`).
`EffectorDrawCb_20072930` (`0x20072930`, `AnimPolyBlend` / particle sprays)
reuses `g_pBatch_vertex_buffer_base` as 64-byte linked-list bucket headers,
leaving non-zero words at `+0x0c/+0x1c/+0x2c/+0x3c`. Consequently,
`DeformVerticesAlongNormalsWave` (`0x200432f0`, `if (pfVar4[3] == 0.0)`) skips
deforming the leading vertices of `NoDeformEdges` faces, matching EffectLab's
bottom-left tile deltas on `MorphN01, 03–07` (`Animation01, 03–07`) while
`MorphN02` (which comments out `NoDeformEdges`) matches `0/0` in crop.
`ShineNative` intentionally does not imitate this UB.

`OGLTextureLayerPartial` owns its modifier pointer array, modifier objects,
animation record and animation map-name storage; current texture and sequence
texture pointers refer to shared registry objects. `CopyTextureLayerDeep`
(`0x200409a0`) copies the owned records but retains texture pointers, and
`DestructTextureLayer` (`0x20040860`) frees the owned allocations. The byte at
layer +0x0d selects coordinate generation. Modifier tags established by the
compiler and dispatcher are 1 transform, 2 turbulence, 3 scroll, 4 constant
scroll, 5 scale, 6 stretch, 7 rotate; layouts for the 0x0c pair, 0x1c transform,
and partially understood 0x1c turbulence/stretch records are annotated.

`UpdateTextureLayerAnimatedFrame` assembly (`0x200407e8`–`0x2004081a`)
computes `ftol((global_time - entity_start_time) / frame_time) + offset`;
looping then takes a signed remainder by frame count. A nonzero frame time and
first texture are checked, but no local zero-count guard precedes that division.
Valid input constraints, runtime behavior, modifier parameter units, and
floating-point rounding remain unverified.

#### Texture-coordinate modifier parser

`ParseEffectorTextureCoordinateModifiers` (`0x2003c4b0`) allocates a separate
12- or 28-byte record per modifier. It appends the pointer on success, deletes
the record on failure and shrinks the pointer array after parsing. `Scroll`
and `ConstScroll` share a parser and supply different evaluator tags (3 and 4).
`ScrollVertexTexcoords` (`0x20043fe0`) multiplies each component by the
frame delta, subtracts its ceiling, then adds that offset to each vertex
in the selected UV set. The offset is in `(-1, 0]` for ordinary finite inputs.
The outer parser checks the value or name for nonempty input but passes only
the value to the nested parser.

The script token tables and compilers at `0x2003bc80`–`0x2003c480` establish
the following field associations, not necessarily the evaluator's units:

| Modifier | Field offsets and script tokens |
|---|---|
| Turbulence | +0x08 Const, +0x0c Scale, +0x10 Start, +0x14 Freq |
| Stretch | +0x04 Form (integer), then Const, Scale, Start, Freq at the same offsets |
| Scale | +0x04 UScale, +0x08 VScale |
| Scroll and constant scroll | +0x04 UScroll, +0x08 VScroll |
| Rotate | +0x04 Angle, +0x08 Time |
| Transform | +0x04 VecsU triple, +0x10 VecsV triple |

`GenerateAndModifyLayerTexcoords` (`0x2004a040`) passes the rotate record's
+0x04 value to its indirect evaluator, not a pointer to the record; how the
parsed Time value affects behavior is unresolved. The compilers return success
at end of token input without visibly checking that every parameter appeared;
the allocator wrapper does not itself clear memory. Whether the underlying
allocator clears it, and whether omitted parameters occur in actual scripts,
are unverified. These observations are annotated in Ghidra; no runtime tests
were performed.

## Other important unresolved observations

* The non-square/non-power-of-two branch of
  `BuildHeightmapNormalVectorMipChain` (`0x2006cd80`) allocates a one-level
  output then falls through to another allocation and overwrites the output
  pointer; assembly at `0x2006d21b`–`0x2006d3c0` confirms the sequence.
  Reachability, ownership implications and impact are not runtime verified.
* `ComputeDepthOccludedSpriteColor` (`0x20076e10`) uses ECX for its object and
  a stack output pointer and returns with `ret 4`, as shown by its assembly.
  Ghidra's current decompiler prototype is wrong; the available prototype
  parser rejected the explicit `__thiscall` declaration. The ABI is recorded
  in a Ghidra comment; do not translate the decompiler output as written.
* Existing type names and earlier comments are hypotheses to cross-check, not
  proof that the corresponding ABI or ownership model is fully understood.
# Experimental Rust driver probe milestone

The opt-in Rust initializer loads `opengl32.dll` and `gdi32.dll`, checks a
small set of exports needed for future context creation, releases both library
references, reads existing engine video cvars, and attempts a temporary hidden
window and WGL context. It queries GL_RENDERER, tears down the temporary
resources, and intentionally terminates. A Wine synthetic test covers the
normal probe, cvar lookup, missing-export and missing-cvar failures, and the
window-creation failure path on headless Wine. Successful graphics setup still
requires a graphical runtime test. This is not the
original complete entry-point resolver, driver-selection/fallback logic, or a
working renderer. The original loader at `ShineEng.dll:0x1013bbbb` passes its
fifth stack argument to renderer vtable +0x2c as the title; the Rust probe does
not yet dereference it.

Static inspection of `RendOGL.dll:0x2005ac90` shows the original loads the
selected driver and GDI32, while `0x2007b6a4` calls that routine before
resolving GL functions and selecting a video mode. The Rust probe deliberately
uses the default system driver until selection and cvar handling are recovered.

The renderer factory copies interface +0x84 to the lookup callback used by
`0x2007ae10`; assembly confirms cdecl with one name argument and the integer
value is at returned cvar +0x10. The Rust path reads width, height, fullscreen,
position and pixel depths, rejecting missing or unreadable values and unreasonable
dimensions/depths. It does not register cvars, mutate flags, or implement the
original video-mode fallback. The callback was subsequently verified in one
real engine run.

A subsequent real run confirmed the settings callback returned 2560x1600,
fullscreen 1, 32/16/8/8-bit color/depth/alpha/stencil. The temporary WGL
bootstrap uses the requested pixel depths but deliberately ignores fullscreen:
it uses a hidden window and does not change display mode or retain the context.
The original fullscreen path uses ChangeDisplaySettingsA before window
creation. The probe does not replace engine window ownership or shutdown.

The private WGL bootstrap was verified in a graphical user run on Mesa Radeon.
The next version uses the engine-provided title, window procedure and instance
for a hidden temporary window, publishes HWND to the engine output while it is
alive, then restores the prior output during cleanup. Interface +0xa0 and +0xa4
are pointers to HINSTANCE and WNDPROC storage, confirmed by instructions at
0x2007b72a; +0x9c is the HWND output pointer. The window is not shown or focused,
fullscreen mode is not set, and no context or renderer object survives the
intentional stop. Headless Wine tests cannot exercise successful publication;
engine-procedure interactions and restoration need a graphical real run.

A graphical run subsequently confirmed temporary engine HWND publication,
WGL context creation, and restoration of the prior HWND. The next milestone
applies the unconditional fixed-function subset of `InitializeOpenGLRenderState`
(`0x20055a80`) while that context is current, checking GL errors before and
after. It does not initialize texture filters, renderer-side caches,
multitexture/cubemap features, or the real default and fog textures. The
default images are archive-loaded; the fog image depends on an initialized
lookup table and has not been replaced by an invented placeholder. Tests verify
the state call sequence using a mock.

The next graphical user run reached the success return after the GL state
operation; this confirms its error checks passed in that context. A subsequent
milestone generates candidate 256x32 fog pixels from the x87 assembly at
`0x20044900` and uploads them to a temporary GL texture, checks its dimensions,
then deletes it. The table builder at `0x2006f917` fills 256 floats using
`pow(i/255, 0.5)`. The Ghidra decompilation of the lookup omits intermediate
arithmetic; see the assembly and Ghidra annotation. Exact x87 rounding and
byte-for-byte DLL output have not been compared. This probe does not create an
engine texture-registry entry or implement the archive-backed default images.

The selected DLL was subsequently checked in isolated 32-bit Wine: an x86
bridge reproducing the table builder's x87 instructions and calling its
`_CIpow` import matched all 256 candidate float entries bit-for-bit. With
that table installed temporarily, the DLL lookup matched all 8192 generated
alpha values. The previous uncertainty about rounding is therefore resolved
for this DLL and oracle environment, not universally for every CRT/CPU or the
texture registry/upload path. The table is restored after comparison.
