# Startup analysis batches

Target: `Bin/ShineEng.dll`, SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
Addresses below use image base `0x10000000`. These observations are not
proof that all startup paths have been traced.

## Static registration before engine startup

The [DLL entry point](../decomp/src/ShineEng/crt_start.cpp) (`10150c9b`)
runs the optional raw hook and CRT setup before `DllMain` on attach.
Process attach allocates an initial 32-slot exit table and calls `_initterm`.
If `DllMain` rejects the attach, the entry point calls CRT teardown.
On process detach the CRT walks the exit table backwards and frees it.

The [array iterators](../decomp/src/ShineEng/crt_arrays.cpp) use SEH to
destroy completed elements in reverse order when construction fails.
`10150b6b` reads exception pointers from the parent frame. The filter
(`10150b8d`) calls `terminate` for MSVC C++ exceptions during cleanup
and continues the exception search for other codes. The [type information
vtable](../decomp/src/ShineEng/crt_type_info.cpp) begins at `1015cd50`;
the preceding word points to its complete object locator.

The CRT initializer table has 450 non-null pointers at `10168004..10168708`.
Of these, 435 call an initialization helper and tail-jump to a helper that
registers cleanup through `RegisterExitCallback` (`10150a1b`). The other 15
jump directly to an initializer. The [VC6 registration units](../decomp/src/ShineEng/registration/),
hierarchy and color tables reproduce all 450 entries in order when their
COFF relocations are resolved at the original addresses. VC6 shares
destructor guard bits within a translation unit. The AI world and extended
data classes each share a guard byte between the registry and hierarchy
node (masks 1 and 2); the name table uses the same pattern for its two arrays.

Two ten-byte helpers tail-jump to separate constructors. `10123b40` loads
`10348d98` and jumps to `10124250` (the command argument fallback and raw
tail); `101478e0` loads `1046cbd0` and jumps to `1013b220` (four zeroed CPU
info words). Ghidra includes the destination instructions in each helper's
body size. The [C++ comparison](../decomp/src/ShineEng/startup.cpp) checks
both source and destination ranges separately.

`1012d4f0` stores the result of [WinsockLoadFunctions](../decomp/src/ShineEng/winsock.cpp)
in `103b1a60`. The loader checks for `" -notcp"` and `" -NOTCP"` as substrings,
then loads `wsock32.dll` and resolves 20 names in order. A failed lookup
returns zero and leaves earlier function pointers in place. `1012f7a0`
publishes the memory allocator pointer before installing the concrete pool
vtable and jumping to `101306b0`.

The [memory pool](../decomp/src/ShineEng/memory_pool.cpp) builds 49 size
classes from 8 to 32768 bytes. It maps each request through 32768 to the
first class that fits. Each class keeps separate lists of pools with and
without free blocks. The last release in a pool frees the entire region.
Larger allocations have their own page-rounded region. The top address byte
selects one of 256 metadata pages; the next byte selects a 32-byte record.
`CMemoryPool::GetAllocationSize` (`10130670`, slot +0x14) returns the class
size for pooled blocks and the requested size for direct allocations. A
direct allocation resized within its committed region keeps its address;
`1012fd10` updates its requested size without adjusting the usage counters.

The [allocation wrappers](../decomp/src/ShineEng/allocation.cpp) return
null on size zero and ignore null on deletion. `AllocateTaggedMemory`
(`1000cf40`) passes the caller's label to slot 0. In the VC6 catch blocks a
`char*` exception is thrown again by value. Other exceptions log the context
at host slot +0x44 and rethrow. These are static findings; allocator failure
and exception propagation have not been tested under Wine.

The calls distinguish 170 tagged AI registrations (`10149ba0`), 106 factories
(`1014a030`), 100 hierarchy nodes (`1014c1c0`) and 28 named callbacks
(`10112250`). The factory declarations pass `1033ccf8` for server objects
and `10342878` for ideal extended data. Some factories appear before their
registry constructor. Preserve this order when linking. Matching a registration
verifies the call site; the callback body needs its own comparison.

The [registry methods](../decomp/src/ShineEng/registry.cpp) explain this
ordering. Insertion checks the first link and initializes the buckets on
first use. `RegistryConstructDualIndex` (`10149c60`) preserves the existing
contents if all 512 sentinels have both links. The hierarchy constructor
(`1014c1c0`) also preserves links established by children registered before
their parent. The root is its own parent. `HierarchyNodePrintTree` walks
children in reverse registration order and marks the last child with `!`.

`ClientInitializeGlobalVectorArrayRecords` (`1000a540`) passes
`CLightStyle::InitializeLightStyleFrames` (`1000a590`) and `FreeArrayAtObject4`
to the CRT array constructor iterator. The constructor clears the frame array
of each of 256 light styles without writing the fade owner or current color.
`CClientGame::ParsePipeDelimitedFloatVectors` (`1000a5d0`) replaces the
frames with colors parsed between adjacent `|` delimiters. One value
produces grayscale, two supply red and green with blue set to one, and
three supply RGB. All three cases set alpha to one. Other conversion counts
retry the same field without advancing, including four successful conversions.
The separate `LightThink` callback (`1011e0b0`, registered at `1011e070`)
sets the next think time to server game time plus the double constant 0.1.

## Current scope: stop at the renderer boundary

The immediate target is everything up to, but not including, renderer
initialization. On the non-dedicated path, `CRealShineApp_mfInitialize`
calls virtual +0x1c at `1013ce9d`; the concrete `1013c280` opens the
keyboard first and calls `InitializeSelectedRenderer` at `1013c2d0`.
Stopping immediately before that call avoids loading either graphics driver.
This boundary is independent of whether the chosen renderer is OpenGL or
Direct3D. A Win32 **log window** is created earlier by
`CreateShineLogWindow` (`1012e120`), so “before OpenGL” does not mean
“before any window creation.”

### Pre-render implementation ledger

| Component | Evidence and observed behavior | Replacement status |
| --- | --- | --- |
| Configuration | `1014df10` opens a file, returns 0 if open fails, otherwise parses and closes it. `1014dfe0` reads through a 0x400-byte line buffer, recognizes sections, `;` comments, and `key=value`; trims spaces and tabs around section names, keys and values. It retains ordered records including duplicate keys and also has an encoded-data mode. | Partial: complete malformed-input, line truncation, encoded-data and persistence behavior need tests. |
| Config lookup | `1014ec20` scans sections in order using `_stricmp`; `1014ec90` scans keys in order the same way, returning the first matching record. `1014f0b0` returns the supplied default if its value pointer is null. An ordinary nonempty value returns its pointer. | First-match semantics matter for duplicates; empty-value records enter encoded mode, so do not equate every syntactically empty value with an allocated empty string. |
| CLI | `ShineRun` splits the raw mutable command line as described below; `10124ad0` copies at most 50 argument pointers. An exact case-sensitive `-safe` match causes six extra entries to be appended, in order: `-stdvid`, `-nolan`, `-nosound`, `-nocdaudio`, `-nojoy`, `-nomouse`. Later `10124a20` option lookup is case-insensitive and skips argv[0]. | Bounds and edge cases need verification before claiming a complete equivalent parser. |
| System/log | `101478f0` installs the system interface, creates `ShineWinLog`, initializes fields and clears the renderer pointer; `10130a40` saves the current directory. The log creates Win32 window and edit controls and a dedicated-server input control when applicable. | Standalone Rust can use another logger deliberately; a drop-in replacement must preserve the interface and failure paths. |
| Timing | `1013b230` identifies CPU features and estimates a TSC scale using performance counter calls and `Sleep(100)`. | Modern monotonic timing is a possible standalone choice, not binary-compatible calibration. |
| Directory defaults | Virtual +0x2c jumps via `10130b00` to recovered function `10147b70`, which registers ten cvars and reads `[Directories]` strings into globals. Defaults include `../Data/Cache`, `System`, `Maps`, `Models`, `Textures`, `Sounds`, `Music`, `Scripts`, `BotMaps`, `Demos`, `Effectors`, `HWEffectors`, `Terrains`, `Video`, and `Save` (each with the `../Data/` prefix), plus `CDPath=D:`. | Buffer bounds, config failure paths and consumers remain incompletely analyzed. |
| Input setup | `101478a0` constructs an 8-byte input object, clears binding state, invokes `SPI_jnmInit` (a no-op in this build), and enumerates `[Input]`. Virtual +0x10 loads `[Engine] InputDevice`; +0x14 returns 1. The actual keyboard-opening call occurs at `1013c29d`, before the boundary. | Binding callback and concrete keyboard implementation/failure behavior still need tracing. Mouse opening in `1013c030` occurs **after** the renderer call and is outside this cutoff. |
| Localization/profiles | `101279f0` loads `Strings.ini`, selects `[Engine] Language` default `English`, enumerates that section, and destroys the temporary config. `10126570` loads `Profiles.ini`, enumerates `[Users]`, and destroys it. This profile enumeration is separate from the earlier profile selection. | Callbacks, duplicate behavior and missing-file side effects remain to be characterized. |
| Console and commands | `10124b80` installs callback pointers and registers a variable/command. `10144fc0` reads console config and allocates 0x200-byte strings for message, scrollback and history arrays. Defaults include `LineMessageMax=32`, `MaxLines=128`, `LinesHistory=64`. `10124270` initializes an 0x2000 size buffer and registers six commands. | Registration and parsing semantics need oracle tests; these are not mere logging no-ops when retaining the engine. |
| Cvars | `10125bb0` lazily initializes lists, refuses an already-linked object or duplicate names, copies a default string and caches numeric forms, then may override from config and normalizes several boolean spellings. `10124430` prepends command entries and rejects duplicate command names. | Cvar and command lookups have different case behavior; numeric conversion, override mapping and collisions are not yet fully verified. |
| Network and server | `10003b10` handles `-record`/`-listen`, allocates connection records and an 0x2000 buffer, registers variables, and either sets up local buffers or initializes configured transports. `100530f0` registers server variables, initializes list sentinels, allocates tables and rule state. | Executed before renderer in the original; defer only in a standalone design. See `NETWORK-RE.md` for deeper analysis. |
| Client/screen | When the client gate is nonzero, `10045b40` registers screen cvars and two commands, and `1001a080` initializes an 0x400 buffer, client state, cvars and demo commands. | Further receiver-state and transitive side effects remain open. |
| Disc and startup commands | `1013d370` conditionally checks the disc; `1013cc10` enumerates `[StartUp]`, appending matching command values. | The original's check and queued commands are observable; omitting either in a standalone prototype is an intentional change. |

The [configuration code](../decomp/src/ShineEng/config.cpp) at `1014de40`
takes a comment delimiter as its second explicit argument and calls `Load`
immediately. A key with no value starts Base64 decoding on subsequent lines.
`1014dfe0` carries partial bytes between lines and returns to plain parsing
on a padded line or a non-alphabet character. The default parse-error handler
logs a line and position and returns zero, so parsing continues. A successful
return from `Load` therefore does not guarantee a clean file.

The save callback (`1014e6b0`) writes nonempty plain values directly.
Leading or trailing whitespace, control bytes or high-bit bytes select
Base64 output with 76-character lines and a closing comment containing
`/` and the key name. These are static observations; the Rust subset
parser and the save path have separate coverage below.

These are subsystem boundaries and partial contracts, not a fully reversed
implementation. The pre-existing first-use trace stops at log-window creation
in its headless environment, well before the renderer boundary. Reaching the
cutoff with equivalent state requires a working graphical Windows/Wine run,
further static analysis of the outstanding callbacks, and differential tests.

`src/startup.rs` now contains portable, test-only candidates for command-line
splitting, safe-option expansion and lookup, plus an ordered byte-oriented
subset of configuration parsing. Unsupported empty/encoded values are rejected
rather than silently misparsed. These candidates have not been compared
against the DLL; the DLL still performs the rest of startup.

The default-on Windows bridge, disabled with `SHINE_REPLACE_STARTUP_OPTIONS=0`,
replaces eleven known direct calls to `10124a20`, including dedicated, record,
listen, server-slot and transport option checks. It checks the engine identity, compares sample cases with the
original DLL before installation, and guards the call bytes. It uses the CRT
case comparison, not the portable ASCII-only helper. Indirect calls remain in the
DLL. The oracle temporarily substitutes the DLL's argument globals before
startup; concurrent readers are not tested. No interactive validation yet.
`scripts/test-default-hooks.py` verifies the oracle and installation under
Wine; its hooks-only run does not execute the patched call sites.
The user subsequently reported that the default-on option replacement build
launched and worked in the game; this does not establish coverage of every
option, locale or failure path.

The default-on pointer-array constructor replacement `101507a0` covers five
known direct configuration call sites; `SHINE_REPLACE_POINTER_ARRAY_CONSTRUCT=0`
retains the original. It writes the engine vtable, capacity, count and
allocation quantum, requests wrapped `capacity * 4` bytes with the engine
allocator when nonzero, and returns the receiver. A controlled-allocator
DLL oracle checks object bytes, return, requested size/label, allocation
failure, overflow and unaligned objects. The original constructor installs an
SEH frame; the Rust bridge does not reproduce allocator-exception unwinding.
The oracle temporarily substitutes the global allocator and is not tested
against concurrent readers. No interactive test of this batch is claimed.

The default-on startup config-string bridge replaces four calls to
`1014f0b0`: profile selection, render-device selection, localization language
and input-device selection. It calls the Rust `1014ec90` replacement when
enabled, otherwise the original, and returns its non-null value or the supplied default. A synthetic
config-object oracle checks case-insensitive matches, missing sections/keys,
empty strings, null values and null/non-null defaults against the DLL. Disable
with `SHINE_REPLACE_STARTUP_CONFIG_STRING=0`. Other call sites continue to
use the original; no interactive verification of this batch is claimed.

The configuration section lookup (`1014ec20`) is also replaced by default at
its six known direct callers, including key lookup and section enumeration.
`SHINE_REPLACE_CONFIG_SECTION=0` opts out. A DLL oracle tests null section,
missing and case-insensitive matches, duplicate sections, ignored record
types and nonpositive counts. The downstream config-string oracle executes
after installation, exercising the patched lookup via the real key-search
function. The unusual concurrent-shrink branch delegates resizing to the
engine, but concurrency and indirect callers are not tested.

The integer configuration getter (`1014f120`) is replaced at the five
`ConsoleInitialize` calls by default, with `SHINE_REPLACE_CONFIG_INTEGER=0`
as opt-out. It retains the DLL string getter and the DLL's imported `sscanf`,
including returning key-pointer bits when conversion fails. A Wine DLL oracle
compares missing keys, signed values, malformed input and a large overflow
input. Other direct callers, including the later application initialization
call at `1013d2c6`, remain in the DLL. Interactive testing is pending.

Three additional default-on replacements cover startup:

* Float config getter `1014f0e0` at `ConsoleInitialize` call `101450ba`.
  `SHINE_REPLACE_CONFIG_FLOAT=0` opts out. The original string lookup and
  imported `sscanf` remain; malformed conversion retains key-pointer bits.
  DLL comparison covers normal, missing, malformed, overflow and signed-zero
  inputs. The two UI callers remain in the DLL; x87 exception state and
  unusual NaN patterns are not established.
* Console-variable string getter `10125330` at command registration call
  `10124438`. `SHINE_REPLACE_CVAR_STRING=0` opts out. Variable search uses
  its Rust replacement when enabled and otherwise the DLL. DLL comparison uses a temporary synthetic registry, restored
  immediately afterwards, to cover case, missing variables and null strings.
  Other callers remain in the DLL.
* Case-sensitive command-name search `101244e0` at console-variable
  registration call `10125c34`. `SHINE_REPLACE_COMMAND_LOOKUP=0` opts out.
  A temporary, restored synthetic list checks empty, first, later, missing and
  case-different entries. Concurrent mutation and indirect calls are untested.

These batches have not been tested interactively. Wine tests check each new
opt-out individually as well as default installation.

The case-insensitive console-variable list search (`101251c0`) is now
default-on at registration (`10125c00`) and the DLL string getter
(`10125335`); the Rust string getter uses it too when enabled.
`SHINE_REPLACE_CVAR_FIND=0` independently falls back to the original search.
The DLL oracle checks a temporarily substituted, restored synthetic list,
including empty, first and later nodes, case and missing names. Other direct
callers and the renderer's function pointer remain in the DLL. Concurrent
mutation and interactive testing remain unverified.

Section-name enumeration (`1014ea20`) is default-on at `1014e9cc` in the
configuration-saving path, which is not established as part of the observed
pre-render trace. `SHINE_REPLACE_CONFIG_SECTION_ENUM=0` opts out. Its DLL
oracle covers root enumeration, duplicate names, ignored records, nonpositive
counts, absent section and callback early-stop. The section lookup can fall
back independently. Mutation during callbacks, indirect callers and actual
configuration saves remain unverified.

The config key lookup (`1014ec90`) is replaced at its one known DLL direct
call and used by the Rust config-string bridge. Disable it with
`SHINE_REPLACE_CONFIG_KEY=0`. When section replacement is enabled it calls
the Rust section lookup; otherwise it calls the DLL. The Wine oracle compares
key matching, first duplicate, record types, count boundaries and output
values. Concurrent resizing, aliasing of output pointers and interactive
behavior remain unverified.

The user reported that the game loaded and worked with the key-lookup build;
that confirms the tested game configuration, not all input or mutation paths.

Configuration key enumeration (`1014ea90`) now has a default-on Rust bridge
at the four startup callers (profiles, localization, startup commands and
input bindings). `SHINE_REPLACE_CONFIG_ENUM=0` opts out. Its DLL comparison
checks ordered duplicates, ignored record types, null values, absent sections,
count boundaries, and callback early termination. Two other known direct
callers remain original. Concurrent mutation and interactive startup with this
new batch have not been verified.

## Startup to menu: static reconstruction

This section traces the ordinary non-dedicated route, not a successful runtime
recording. `Bin/Shine.exe` SHA-256
`4b458184aadb529685f045264488f1f29af9c64719362ec6f36ee8eb277e37d7`
has preferred base `00400000`; the engine hash and base are above. Addresses
are virtual addresses at those bases. The local `NMG/HTT/Bin/*.ini` files
are examples from this installation, not immutable defaults.

### Executable and profile

* The PE entry `00401076` is CRT startup. Its WinMain at `00401000` calls
  `FindWindowA` but ignores the return, stores the instance, show command and
  command-line pointer, calls the imported `ShineRun`, and returns 1.
  The executable exports getters for those three stored values; the imported
  engine calls the getters. This is not evidence of single-instance enforcement.
* `ShineRun` (`101498b0`) takes the executable's mutable command line and
  splits it in place, beginning `argc` at 1 with an empty argv[0]. It skips
  signed bytes outside `!` through `~`, then consumes bytes greater than
  space except DEL, overwriting delimiters with NUL. It caps argc at 50;
  it does not implement Windows quote parsing. It passes argc/argv to
  `RunShineEngine` (`1013df70`). The VC6 scope record at `1015c9e0` points
  to the exception filter at `10149975` and handler at `1014998c` inside
  [ShineRun](../decomp/src/ShineEng/entry.cpp). The filter calls `1005db80`
  (returns 1); the handler calls host slot +0x48 with `"RunShineEngine"`.
  The alternate export `SPI_jnmShineRun` (`10149880`) gets the same launcher
  values but passes MSVCRT's `__argc` and `__argv` directly.
* `RunShineEngine` loads `Profiles.ini`, reads `[CurProfile] Profile` with
  default `Shine`, appends `.ini`, loads that profile, and releases the first
  config object. It initializes command-line state, recognizes `-dedicated`,
  constructs a 0x48-byte `CRealShineApp`, seeds `rand` from `timeGetTime`,
  invokes its virtual initializer at +4, prints system information, invokes
  virtual +0x24 (message loop), then calls `1013b9d0`. The app constructor
  saves the working directory via `_getcwd` and reports failure.
  Note that the profile filename is dynamic: `Shine.ini` is the default,
  not necessarily the actual file.

The experimental native scaffold reads `Profiles.ini`, selects the second
filename (default `Shine.ini`), and reads that file using the existing
ordinary-text subset parser. Missing files yield empty configurations. It models
command-line copying, `-safe` expansion and `-dedicated` detection, then models
the app constructor with an owned working directory and five zero fields. It
uses console diagnostics in place of the original Win32 log window; it does not
construct an ABI-compatible system interface or vtable. The partial app
initializer restores the original argument list and
models the fixed `../Data/Shine.spk` call to the return-zero stub; it does not
open a package or reproduce the original log header. The system initializer's
CPU probe reads CPUID leaf 1 on x86, masking EAX to `0x3fff` and mapping EDX
bits 23/25 to engine flags `0x2`/`0x8`. Non-x86 or unavailable leaf 1 stops.
The scaffold approximates the 100 ms RDTSC calibration using Rust's monotonic
clock and retains seconds per tick; it rejects unavailable TSC, zero ticks and
invalid elapsed time. The DLL uses Windows performance counters and does not
visibly guard a zero tick delta. The approximation has not been compared against
the DLL. Legacy classification, CPU logging and the engine timing global remain
unimplemented; later device callbacks have not been implemented. The recovered
system vtable slot +`0x2c` callback registers ten `vid_*` variables,
then copies 16 `[Directories]` settings (including `CDPath` default `D:`).
The Rust sequencing model uses an owned, initially empty startup-only registry
for those ten variables, with `[Screen]` overrides and boolean normalization.
It accepts a bounded simple-decimal subset and rejects other formats. Rust float
conversion is not verified against the DLL's parser; command collisions, engine
linked lists, allocator, and registry ABI are not emulated. Startup retains
owned directory bytes. `DispatchCommandLineArguments` (`10147fa0`) visits
indices 1 through argc-1, and this app's +`0x50` callback (`10147fe0`) only
checks for `-help` case-insensitively. The Rust model uses the initializer's
original argument list and stops on help before its logging and cleanup.
Otherwise it reads `[Engine] RenderDevice`, default `auto`, models the app's
return-one +8 stub (`101479e0`), and enters input initialization (`101478a0`,
vtable +`0xc`). The native-owned input model clears two fields and binding
states as in `1005db90`; it starts with an empty table and does not model the
DLL's vtable or heap. `SPI_jnmInit` (`100041f0`) is a no-op in this build.
If `[Input]` has records, startup stops before the unrecovered callback
`10147310`; otherwise it reads `[Engine] InputDevice` (default `auto`) and
models the return-one +`0x14` stub. It then samples `timeGetTime` on Windows
(wall-clock fallback on Linux) and seeds an owned MSVCRT-style PRNG candidate.
This does not seed the host CRT or model CRT thread-local state and has not
been compared against the DLL's runtime. The DLL calls
`NameTableFindOrAdd("Shine", 1)` (`1014c9f0`), lazily initializing its table
from the static `None` entry (ID 0, flag 1), then validates it.
The DLL hashes uppercased bytes into 8,192 buckets and uses `_stricmp` for
lookup. Its 64-byte `strncpy` can leave the search key unterminated. On a
miss, mode 0 returns ID 0. Other modes reuse the last free ID or append a
slot and copy the original string. Mode 2 sets flag 1 only on new entries.
`NameTableValidate` (`1014cdc0`) checks the count and duplicate ID marker,
then compares adjacent names in each bucket chain. `NameSubsystemShutdown`
(`1014ce80`) frees only entries with flag 1 clear.

The owned model starts with `None`, inserts `Shine`, and supports bounded
ASCII case-insensitive lookup and insertion modes. Its unique-entry invariant
covers the initial validation path. It does not emulate hash buckets, ID reuse,
locale, allocator, pre-existing DLL state, or original ABI. Empty, long and
non-ASCII names are rejected rather than approximated.
`LocalizationLoadDefaultFile` (`10127bd0`) requests `Strings.ini`; the
loader selects `[Engine] Language` from the active profile (default `English`)
and enumerates that section from the strings file. Static assembly at the
undefined callback `10127a90` interns each key and stores the string by ID;
if a record exists it compares the values with `_stricmp` and replaces only
when they differ. The native scaffold models this for the supported text
subset, preserving byte values and insertion order. It rejects differing
non-ASCII duplicate values because locale-dependent comparison is unresolved.
It does not reproduce allocation, logging, ABI, or pre-existing DLL state.
A missing file is treated as empty by the scaffold, not established as
DLL-equivalent. `ProfilesLoadDefaultFile` (`10126710`) reopens `Profiles.ini`
and enumerates `[Users]`. Callback assembly at `10126600` interns each key and
stores its value by ID, preserving the old value when `_stricmp` considers it
equal and replacing it otherwise; `10126480` grows the indexed record table.
The owned fresh-state model supports ASCII comparisons and rejects differing
non-ASCII duplicates. It does not reproduce allocation, logging, pre-existing
state, locale, or ABI. Missing files use the scaffold's unverified empty-file
policy. `InitializeCommandCallbacks` (`10124b80`) chooses the little-endian
branch, assigns six conversion callback pointers and a zero flag, registers
`registered` (default `0`, optional `[Host] registered` override), and
registers command `path` with handler `100041f0`. The scaffold records the
callback RVAs and owned registration metadata, not callable pointers or DLL
registry nodes; it accepts only a restricted numeric/boolean override subset.
This assumes fresh registry state and does not execute the command. The next
boundary is inside `ConsoleInitialize` (`10144fc0`). Its supported prefix reads
console colors, counts, font and game-string settings, clamps the message count,
and allocates 512-byte line, history and input buffers. The owned model bounds
counts to 4096, requires complete simple numeric values and accepts only the
`auto` font; these restrictions do not reproduce the DLL's unchecked `sscanf`,
allocation failures or fatal error handler. It zeroes whole owned buffers,
while the DLL only initializes their first byte. The interface at `10460ae0`
is the constructed app; vtable slot `+0x34` resolves to `101309f0`, which reads
RDTSC, scales by the calibrated seconds per tick and 1000, and calls `ftol`.
The scaffold approximates this twice with f64 and truncation, rejecting values
outside positive i32 range; x87 rounding and runtime equivalence are unverified.
It models fresh-state registrations of `con_predict` (default 2),
`con_ScreenStatFont` and `con_Enable` (both default 0), including supported
`[Console]` overrides. `CommandSystemInitialize` (`10124270`) initializes an
8192-byte size buffer with used length and bit offset zero, then registers
`ParseCommandLine`, `exec`, `echo`, `alias`, `cmd`, and `wait`; the existing
`path` command precedes this initialization. `CommandRegister` prepends
entries, so the resulting list has reverse registration order. The owned
fresh-state model preserves names and handler RVAs without callable pointers,
does not execute commands or emulate allocator and linked-list ABI, and
zeroes the buffer although the original contents are unspecified. The next
`RegisterGameCommands` (`10144900`) makes 74 additional registration calls;
the owned fresh-state model records their names and handler RVAs in prepend
order. The startup model's earlier known commands and cvars do not collide
with these names. It does not emulate arbitrary pre-existing registry state,
handler execution, logging, allocation or DLL ABI. The next boundary is the
20 game-console-variable registrations in `1013ca20` use the static defaults
and flags at `101970f8`–`101973f0`. Their names have no recognized cvar prefix,
so `10125bb0` looks up the full name in `[Host]`. The owned model registers
them in order with bounded decimal/boolean overrides, retaining original flags
and the registration/override bits; numeric conversion, pre-existing registry
state and DLL ABI remain unverified. The next boundary is
`InitializeServerClientSlots` (`1013c8d0`) processes original initializer
arguments, chooses dedicated or listen mode, defaults nonpositive counts to
16, caps counts at 32, allocates at least four 0xf6f8-byte slots, and clears
them. The Rust model owns a zeroed byte buffer and models these branches; it
stops on the conflicting-option fatal handler or numeric overflow rather than
assuming CRT/error-handler behavior. It does not model slot structure ABI or
allocation failure equivalence. After the slot call the DLL writes app fields
`+0x28=0`, `+0x2c=0x3ff00000`; the next boundary is
`InitializeGlobalBuffer100000` (`1004a0f0`) initializes a 100000-byte
size buffer, sets its overflow flag to zero and clears its used and bit-offset
fields. The Rust adapter zeroes the entire payload, unlike the original's
uninitialized allocator payload, and does not reproduce its ABI. The following
`NetworkSubsystemInitialize` (`10003b10`) first derives `-record`, listen
mode and connection capacity (allocated server slots plus one for a
non-dedicated client). It registers `net_showObjsEfficiency` (default `0`)
and `net_crypt` (default `1`), both with initial flags zero. The `net` prefix
maps configuration to `[Network]` keys `showObjsEfficiency` and `crypt`.
The fresh-state model accepts bounded numeric and boolean overrides.
`NetworkStoreCurrentTimestamp` (`10002840`) converts `rdtsc` using the
calibrated factor and stores a double at receiver offset `+8`. The model uses
the existing approximate calibration and double arithmetic, not x87-exact
arithmetic. The DLL then allocates `capacity` blocks of `0x2a1a0` bytes,
prepending each to a list and writing `1` at offset `0x20`; remaining bytes
are allocator-defined. The Rust model represents only these list links and
markers, without allocating or claiming initialized record payloads. It also
models the subsequent `0x2000`-byte size buffer with a zeroed owned payload,
unlike the original's allocator-defined bytes. It next registers `hostname`
(default `UNNAMED`, `[Host]` key `hostname`, initial flags zero) and
`net_publishmystatus` (default `1`, `[Network]` key `publishmystatus`, initial
flags `0x888`). If the earlier dedicated flag is set, the DLL sets the latter
to float 1 using `%f` formatting, producing `1.000000`; the setter links it
into the modified list only when the string changes. The model accepts a
bounded ASCII hostname subset and bounded status values. It stops before the
network-mode branch at `10003bec`: the relevant global is not assumed to be
zero merely because its static image starts at zero. Its writer at `1012d4f0`
calls `WinsockLoadFunctions` (`1012d2f0`), which searches the raw Windows
command line for `-notcp` or `-NOTCP`, dynamically loads `wsock32.dll`, and
resolves its required functions. That process-level initialization is not
implemented in the scaffold.

The Windows scaffold reads `GetCommandLineA` and can establish zero mode when
that raw string contains either exact disable substring; it does not reconstruct
the raw line from parsed arguments. In that case startup follows the zero-mode
model and stops at `InitializeGameProtocolAndRuleState` (`100530f0`). Other
cases still stop at mode selection because library loading and symbol resolution
are not modeled. Non-Windows startup has no equivalent raw Windows line.
A zero value clears four inline headers and
their payloads (two `0x100`, two `0x2000` bytes) and calls the return-only
`SPI_jnmInit` stub. A nonzero value attempts registration of `serlist`,
`listen`, and `maxplayers` in that order, then initializes transport vtables.
The branch model retains the registration attempts as metadata, not successful
registry insertions: duplicate-name and cvar conflicts can reject a command.
It neither calls handlers nor initializes transports. No DLL runtime
equivalence is established.
This is static analysis, not a DLL-oracle comparison.
The model does not reproduce unchecked DLL fixed-buffer copies. The Windows DLL-backed launcher supplies
raw WinMain bytes; standalone native binaries use host-parsed, lossily converted
arguments instead. The model does not publish engine globals or a pointer
sentinel. Only simple ASCII profile basenames are
accepted. Unsupported records and non-missing read failures stop explicitly; config object layout,
encoded data, Windows filename behavior and equivalence to the DLL remain
unverified. The original uses a fixed local buffer without a visible bounds
check; the scaffold retains filename bytes in a Rust vector instead.

### Engine initialization sequence

`CRealShineApp_mfInitialize` (`1013cc30`) executes the following order.
The branch on `DAT_101ebcd0` is the observed client-enabled gate; its full
value semantics and relationship to `-dedicated` are not yet established.

1. Log startup; attempt `../Data/Shine.spk` registration via `1014d1b0`.
   Its downstream `10118bd0` is a return-zero stub in this binary: do not
   infer that this call loads an archive.
2. `InitializeSystemAndDevices` (`10147950`): CPU/timer setup, receiver
   virtual +0x2c, argument dispatch via +0x50, read `[Engine] RenderDevice`
   (empty default), then receiver virtual slots +8, +0xc, +0x10, +0x14.
   The observed +0xc input initializer constructs an input object, calls
   `SPI_jnmInit`, and loads configured bindings.
3. Seed `rand` again, add the `Shine` name, validate the name table; load
   `Strings.ini` and `Profiles.ini` through their respective subsystems.
4. Initialize command callbacks, console, command scripts, game commands and
   server slots, external-language buffer, networking, and game protocol/rules.
   If client-enabled, initialize screen commands/variables and client state.
5. Run disc check `1013d370`: when `DAT_10197338 < 2`, probe drive letters
   c through y for CD-ROM drives and a marker executable; failure logs and
   calls an error handler. Do not assume the handler returns normally.
6. Enumerate `[StartUp]`: `1013cc10` calls `1014ea90`, which visits the
   section's initial snapshot of key/value records in order. Raw disassembly
   of callback `1013cb10` lowercases local copies, compares the **key** to
   `command`, and appends the value plus a newline to the command buffer.
   The callback is not currently a defined Ghidra function. Duplicate keys
   therefore matter: the local example queues `ParseCommandLine` and
   `maxplayers 16` in that order. The exact case normalization and buffer
   execution side effects warrant further verification before a byte-exact
   parser replacement.
7. Virtual +0x1c opens system-dependent devices, fatal-erroring on failure.
   The concrete vtable entry `1013c280` (`OpenSystemDevicesCandidate`),
   calls the keyboard object's +4, `InitializeSelectedRenderer` (`1013bbf0`),
   then `1013c030` (mouse/input device setup); each step gates success.
   `InitializeSelectedRenderer` assembles an engine callback/context table.
   With auto selection it tries `RendD3D8.auto` then `RendOGL.auto`; otherwise
   it uses the configured value. `LoadAndInitializeRenderDriver` (`1013ba10`)
   requires a dot in the selection, derives a DLL name, loads it, resolves
   `PackageRenderConstructor`, constructs the driver and calls its virtual
    initializer +0x2c. Construction or initialization failure returns null.
    The local example specifies `RendOGL.Default`.
    The loader calls the factory with three cdecl arguments and, on success,
    invokes the optional callback before copying six words from the interface
    at +0xac through +0xc4 (excluding +0xbc) to engine globals. It then
    invokes vtable +0x2c via thiscall; on failure it invokes vtable +0x28 with
    argument 1. `ShineRendererInterfaceStartupPartial` in Ghidra records the
    observed offsets, not a complete interface or proven ownership contract.
8. Draw localized loading progress. For client-enabled mode initialize sound
   backend and MCI CD audio. Register the world `map_noareas` variable. Then
   initialize HUD (`Interface.iface`, crosshair textures and weapon resources)
   and `UIInitializeMenuSystem` (`10038a80`).
9. Clear a rendering guard and call `UpdateUiStateAfterMovie` (`10046040`).
   In the normal client branch, if `DAT_101ec5e4 != 4` and either
   `DAT_10198dd0 == 0` or UI state is already 3, it calls `UiSetMenuState(1)`.
   Other branches explicitly choose states 0 or 1 instead, so startup alone
   does not establish that the main menu is always active.
10. Build two 32768-entry square-root lookup tables once, mark app +0x18
    initialized, clear flag bit 1 in three globals. If client-enabled and
    `[Player] Intro_played` defaults to 0, execute
    `aviplay intronmg.avi full` and `aviplay introhtt.avi full`, set the
    config value and save `Shine.ini`. These are synchronous command paths
    in the observed implementation, not merely filenames to enqueue; see
    `AVI-RE.md`. Movies update UI state again when they finish.

### Constructing, selecting and drawing the menu

`UIInitializeMenuSystem` marks its receiver +0x45c initialized, clears two
state fields, sets a first-menu flag, loads `Interface.ini`, reads six integer
settings under `[Standart]`, resets cursor-related managers, and constructs
the console, bot data, in-game and main menus, settings, renderer/video,
single-player, multiplayer, sound, player, calibration, credits, welcome and
other windows. This is eager construction; it does not prove every window is
necessary to draw the first screen. It also creates a message receiver and
releases the temporary interface configuration object.

`UIBuildMainMenu` (`100378f0`) creates a desktop/container and constructs
`MainWnd` from config, adds two status labels, then buttons identified by
`MBSingle`, `MBMulti`, `MBSET`, `MBUsers`, `MBDemos`, `MBIntro` and `MBQuit`.
Demos and intro are conditionally omitted when their configured text compares
equal to the binary's empty-string constant. The local `Interface.ini` gives
`MainWnd` geometry `(22,22,167,181)` and button positions, sizes and
Czech-language text; this file is byte-oriented and contains non-UTF-8 text,
so replacing it with UTF-8-only parsing without a conversion policy is unsafe.
The local file does not establish defaults for other installations.

`UiSetMenuState` (`10039870`) stores the requested state and, if initialized,
sets global UI state `DAT_10176be4` to 3. On its first normal-menu entry it
reads `[Player] WelcomeWin` default 1, may show the welcome window, and
appends `cd play 2` to the command buffer. State 2 has additional client
gating; state 3 selects another window. `UIMenuDrawIfActive` (`10039600`)
draws windows and cursor only when global UI state is 3 and its reentrancy
guard is clear. `RenderGameFrame` (`100460a0`) invokes it when flags include
0x8, after renderer/frame checks; it also draws console when bit 0x2 is set.
These conditions must be satisfied to obtain a visible menu, not just to
allocate the widgets.

The app's virtual +0x24 (`10130fc0`) creates an event, pumps Win32 messages
with `PeekMessageA`/`TranslateMessage`/`DispatchMessageA`, marks shutdown on
`WM_QUIT`, handles inactive/minimized conditions and calls virtual +0x28 with
elapsed time. The [concrete frame method](../decomp/src/ShineEng/app_win32.cpp)
`1013d710` dispatches input, executes
pending commands, updates display mode and network callbacks, runs a server
frame if active, a client frame unless dedicated, and CD-audio update. The
exact route and flags from the client frame to the first menu draw still need
verification; do not treat the presence of `UIMenuDrawIfActive` as runtime
proof that a frame reaches it.

`AdvanceEngineFrameClock` (`1013d430`) accumulates elapsed seconds even on
rejected frames. With `FilterTime` enabled, it waits for 10 ms (20 ms on a
dedicated server) unless timedemo is running. The demo FPS override takes
precedence over `maxFPS`. Accepted frame deltas are capped at 200 ms; the
10 ms floor applies only when both FPS limits are off. The frame publishes
the raw clock and previous frame count before polling devices and increments
the count after diagnostics.

In the DLL, `PumpWin32WindowMessagesAndFrame` (`10130fc0`) sets the exit
flag on `WM_QUIT` and continues draining the queue. Outside dedicated mode,
`WaitForWin32MessageOrEvent` (`10130fa0`) waits up to 50 ms when minimized
or paused and inactive, or 20 ms when otherwise inactive. An inactive
fullscreen iteration skips both the frame call and the timestamp update;
the next delta includes the skipped time. Slot +0x28 receives a double in
seconds from the calibrated RDTSC counter.

The window procedure (`10131180`) translates `MSWHEEL_ROLLMSG` into the
`WM_MOUSEWHEEL` path, emitting a key-down/up pair for 1033 if the signed
high word is positive, 1034 otherwise. `DispatchWin32VirtualKeyEvent`
(`101315f0`) maps letters to lowercase, numpad digits to ASCII digits and
virtual keys `0x5f` and `0xbd` to `-`. `WM_ACTIVATE` goes through
`SetInputSystemActiveAndSoundSuppression` (`10131ea0`), which updates the
active and minimized flags and changes sound suppression on transitions.

### Rust implementation boundary and open work

For a *standalone* first-menu prototype, a plausible design is: load the
selected profile and byte-oriented interface/localization data, create a
window/render surface and input event loop, instantiate the initial menu and
welcome widgets, enter the equivalent menu state, then draw/present frames.
Sound, intro movies, networking, CD checks and construction of other windows
may be deferred **as a design choice**, not as proven equivalent behavior.
For incremental replacement while retaining the original engine, preserve
the original initialization ordering, ABI, globals, callbacks and failure
semantics until individually tested; a minimal standalone design is not a
drop-in replacement for `CRealShineApp_mfInitialize`.

Still required for a faithful straightforward implementation: map all
initialization virtual targets and concrete device/config defaults; recover
the complete interface/config parser and encoding; trace assets, font,
texture and widget draw formats and coordinates; establish client frame
render flags and first visible transition; map input dispatch and all initial
button callbacks; document error/cleanup paths and pre-entry DLL initializers;
and obtain a successful graphical trace through first menu. No graphical
runtime behavior or full startup equivalence is claimed by this section.

The [localization loader](../decomp/src/ShineEng/localization.cpp) reads
`Strings.ini` using the `Engine` / `Language` setting, defaulting to
`English`. Overrides are indexed by interned name. A replacement differing
only in case leaves the existing text intact.

## Observed startup inventory

`progress/startup-first-use.txt` preserves the first-use trace and
`progress/startup-observed.csv` lists its 170 unique engine RVAs in execution
order, joined to names from a saved Ghidra project snapshot. Names may change;
the hash and RVA identify entries. `review_status` is deliberately conservative:
`unknown` means review has not been reconciled, not that no analysis exists.
`assembly_reviewed_static` records an assembly review, not runtime verification
or readiness for replacement. Two entries have been reconciled in this ledger;
the other 168 require reconciliation, not necessarily fresh analysis.

These are observed candidates, **not** a complete or minimal set required to
reach the menu: execution stopped at window creation, and the tracer excludes
DLL-load-time calls, named functions absent from its manifest, inlined code and
other modules. Menu coverage requires a successful graphical trace and further
static investigation. The saved-project names may omit unsaved GUI edits.

### Allocator boundaries reviewed

* `10007b10`: cdecl stack size; returns zero in EAX for zero size, otherwise
  passes size and label `10169f08` to allocator virtual slot 0 and returns
  its EAX. Assembly confirms the previously uncertain return. The allocator
  method removes its two stack arguments. Ghidra finds 208 direct call sites;
  indirect calls and exception/failure behavior are not established.
* `1000a5a0`: receiver in ECX, no stack arguments. If +4 is nonzero it calls
  allocator slot +8 with that pointer and clears +4; always clears +0xc and
  then +8. EAX remains zero on the null branch or the allocator's return on
  the other branch. Object identity, indirect callers and failure behavior
  are unknown. Neither routine has a verified Rust replacement or oracle test.
  `src/native_startup.rs` models the zero-size/dispatch boundary of `10007b10`
  with a Rust-owned allocation adapter for the experimental Linux startup only.
  It does not reproduce the engine allocator, its label, ABI, or lifetime.
  That startup allocates 0x9c bytes as `RunShineEngine` does, then eventually
  stops at network mode selection, or at game protocol initialization when raw Windows `-notcp` disables Winsock, or earlier at help, input-binding or unsupported configuration data;
  no DLL is loaded.

### Clear helpers

`10124c90` clears buffer +0x10 and +0x18 and returns the input pointer in EAX.
`1005ccb0` clears object +8 and +4 and returns zero. Rust candidates are
compared against the DLL on four patterns with surrounding canaries, then
enabled at the four direct sites recorded in `progress/shineeng.json`.
Instruction and DLL guards remain in place; indirect coverage is unknown.
`SHINE_REPLACE_STARTUP_CLEARS=0` disables this batch.

### Input-binding token helpers

`101477f0` measures the leading signed-byte run in `0`–`9` or `@`–`0x7f`,
writes its length and returns the original pointer. `10147820` skips literal
spaces, reports whether the first non-space byte is the delimiter or NUL,
then searches for such a token byte. Its scan does not stop at NUL after an
initial nonzero byte. The Rust candidates intentionally preserve this unsafe
original behavior. The oracle compares all 256 initial byte values, two
prefix lengths and four delimiters with a reachable token; it does not test
invalid pointers, output aliasing, or prove equivalence for all strings.
Six direct call sites are default-on with hash, entry-byte and call-byte
guards; use `SHINE_REPLACE_INPUT_TOKENS=0` to retain original calls.
The behavior lives in portable `src/input_tokens.rs`; Windows ABI wrappers
remain in `src/main.rs`. Linux host tests supplement the DLL oracle.

`1004eef0` was inspected as another candidate: it clears three dwords and
returns the receiver, but its two known references are tail jumps from
apparent initialization stubs, rather than normal calls. Whether they execute
before hook installation is not established, so no hook is installed.

### Script character skipping

`1014f430` advances a cursor past nonzero signed bytes below 0x20 and bytes in
a caller-supplied skip set. On an ordinary non-member exit the original leaves
EAX with the cursor's low byte cleared; on a NUL exit it returns the cursor.
The Rust candidate preserves this incidental register behavior. The DLL
oracle compares cursor and EAX across all initial byte values and three skip
sets; invalid pointers and aliased cursor/set storage remain untested. Nine
direct calls are guarded and default-on; `SHINE_REPLACE_SCRIPT_SKIP=0`
disables the batch. Indirect call coverage is unknown.

The user reported that the preceding build, including the default input token
and clear helper hooks, launched and reached gameplay. That report predates
the script-skip batch. A subsequent user test reported the script-skip build
also worked; it predates the vector-record batch below.

### Client vector-record defaults

`1001bd50` writes 25 fixed 32-bit values at +4 through +0x64, leaves +0
unchanged and returns zero. The record's semantics are still unknown. The
Rust candidate was compared against the DLL using four initial patterns,
canaries and an unaligned receiver. Two direct startup sites are guarded and
default-on; `SHINE_REPLACE_VECTOR_RECORD=0` disables them. Indirect call
coverage and concurrent observation of intermediate writes remain unknown.

### 0x5c-byte pool record

`100f82f0` initializes selected fields of an inferred 0x5c-byte record,
leaving other fields untouched and returning zero. The record's purpose is
unknown. Its portable Rust implementation has a host test and a DLL oracle
checking four patterns and aligned/unaligned receivers. Four direct calls are
default-on with binary and call-site guards; `SHINE_REPLACE_RECORD_5C=0`
retains the original. Aliasing, concurrent observation and indirect coverage
are not established.

## System diagnostics and timing (static)

[RunShineEngine](../decomp/src/ShineEng/app_startup.cpp) (`1013df70`)
seeds `rand` from `timeGetTime` before initializing the devices. The
system report prints memory in KiB but compares the original byte count
against 16,384 for the low-memory warning. The
[CPU probes](../decomp/src/ShineEng/cpu_detect.cpp) use exception handlers
around `CPUID`. The MMX probe also attempts `EMMS`; the SSE probe checks
the feature bit alone.

`SystemPrintFormatted` (`10148640`, host slot `+0x3c`) routes the result of
`vsprintf` by print level. The edit control, in-game console and file are
separate destinations. Level 5 falls back to the edit control on a dedicated
server or before console initialization. Level 14 uses the in-game console
only when `Developer` is nonzero and the console is initialized. Levels 1
and 2 both take the fatal cleanup path, including the call from
`SystemPrintWarningFormatted` (`10148600`). Some destinations interpret the
formatted buffer as a format string again.

`FormatVariadicString101480e0` appends contexts separated by `<-`.
`FormatCriticalErrorWithHistory` (`10148180`) appends its own context,
walks the history backwards, adds exception details when available and
sends the report to level 15. `ShineLogWriteFormatted` (`10148ab0`) checks
for a length above 65,536 bytes only on opening `ShineLog.txt`; a later
flush does not repeat the check. `GetCurrentTimeMilliseconds` (`10148b90`,
system interface slot `+0x34`) returns the low 32 bits of `_ftime` wall-clock
seconds times 1,000 plus the millisecond field.

## Console, command and client initialization

[`RegisterGameCommands`](../decomp/src/ShineEng/engine_commands.cpp)
(`10144900`) installs 74 command bindings. `load` and `save` both point
to the empty routine at `100041f0`; `loadgame` and `savegame` have separate
handlers. `HandleStatusCommand` (`1013e300`) pushes the address of the
three-byte `CNetworkSubsystem::GetActiveClientCount` (`10140cb0`) as the
active-player integer argument. The original code never calls the getter
at that site. The C++ reconstruction preserves this formatting mistake.

The [dedicated console](../decomp/src/ShineEng/console_window.cpp) handles
Enter at `1012e3e0` by clearing the input and appending the text plus LF
to the command buffer. Changing the prefix restarts completion, with
commands searched before variables. The output path (`1012e590`) tests
for more than 600 lines but deletes the first **500 characters**. Its LF
conversion inserts CR even when a CR already precedes the LF.

The headless first-use trace observed each entry below before failing to
create a window. The roles are inferred from static analysis; it was not a
complete game session.

| Entry | Observations | Replacement considerations |
| --- | --- | --- |
| `10124270` | Called from `CRealShineApp_mfInitialize` at `1013cdaa`; initializes a buffer at object +`0x150` with size `0x2000`, then registers six command handlers. | ECX is the receiver. Registration at `10124430` uses ECX plus two stack arguments; its current decompiled signature is incomplete. Shared registry and allocation state require controlled tests. |
| `10144fc0` | Reads console configuration, allocates message/history buffers, obtains interface values and registers three variables. | Large stateful operation with allocation, configuration and interface dependencies; do not replace solely from pseudocode. |
| `1001a080` | Initializes buffer at object +`0x91c` with size `0x400`, registers variables and demo-related commands, then sets object fields. | Many side effects and dependencies; buffer initialization can be investigated independently. |
| `1013ca20` | Calls other initialization routines, registers twenty variables and writes fields +`0x28` and +`0x2c`. | Requires identifying receiver objects and registration semantics before replacement. |

### Shared buffer initializer: `10124c40`

Four direct call sites are known: `10003bb8`, `1001a08f`, `1012427f`,
and `1004a0fa`. The function receives a buffer pointer and signed size on
the stack; the caller cleans the stack. Assembly clamps sizes below `0x100`
to `0x100`, then calls the first virtual method of the allocator object
pointed to by `1034d84c`, with size and the `"sizebuf"` label. It stores
the returned pointer at buffer +`0x08`, the clamped size at +`0x0c`, and
zeroes +`0x10` and +`0x18`. It does not initialize the other fields shown.
The apparent zero-size bypass in the decompilation is unreachable because
the signed clamp executes first.

The default-on Rust bridge now redirects all four known direct calls; set
`SHINE_REPLACE_SIZE_BUFFER_INIT=0` to disable it. An in-process oracle swaps
in a controlled allocator and compares DLL and Rust object bytes, return
value, requested size and label for negative, boundary and large sizes,
aligned/unaligned objects, and a null allocation result. The allocator global
is restored afterward; concurrent readers during this startup-only check
have not been tested. The bridge calls the actual engine allocator during
gameplay. Indirect call coverage, real allocator failures and interactive
behavior of this new batch are not established.
