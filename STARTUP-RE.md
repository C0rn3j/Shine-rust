# Startup analysis batches

Target: `Bin/ShineEng.dll`, SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
Addresses below use image base `0x10000000`. These observations are not
proof that all startup paths have been traced.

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
