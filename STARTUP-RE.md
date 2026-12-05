# Startup analysis batches

Target: `Bin/ShineEng.dll`, SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
Addresses below use image base `0x10000000`. These observations are not
proof that all startup paths have been traced.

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
  are unknown. Neither routine has a Rust replacement or oracle test here.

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

## Console, command and client initialization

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

This is a promising shared replacement boundary, **not yet implemented**.
First establish the allocator method's calling convention, lifecycle and
failure behavior. An isolated original-versus-Rust test needs equivalent
allocator behavior, comparison of all object bytes and allocation requests,
and sizes including negative, zero, 255, 256 and larger values. Redirect
verified call sites only after those checks; guard the selected DLL and bytes.
