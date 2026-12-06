# Networking reverse engineering

This is a **partial, static-analysis ledger**, not an exhaustive map of all
networking functions or structures. Addresses are virtual addresses in the
32-bit `ShineEng.dll` with SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`;
subtract `0x10000000` for RVA. Names below are Ghidra names or descriptive
labels, not necessarily original symbols. No networking behavior here has been
confirmed by packet capture or a live server.

## Master hostname

The string at `10169968` is `hiredteam.cm.ru`. Ghidra finds three direct
references, all passing it to a virtual function at LAN-driver vtable offset
`0x38`, with `this + 0x930` as output. They check `this + 0x934` before
resolving and write `htons(0x73dc)` to `this + 0x932`: decimal port **29660**.
The 16-byte address is consistent with IPv4 `sockaddr_in`, but the complete
address contract and transport are not yet established.

| Function | Observed static behavior |
|---|---|
| `10003470` | Resolve when needed; on failure clear the 16-byte address and set `this+0x92c`; otherwise call another driver's vtable `+0x2c`, setting the flag if it returns zero. |
| `10003500` | Similar, but calls driver vtable `+0x30`. |
| `10003590` | Resolve when needed; clear address on failure. Initializes state including a `0x3c000`-byte region as 1024 records of 240 bytes and schedules `10002db0`. Exact purpose and allocation-failure behavior require further analysis. |

The rewrite's intended default is `htt.rys.rs`, in
`src/network.rs::DEFAULT_MASTER_HOST`. **It is not wired into the launcher or
original DLL:** current fallback still uses the original hostname. Implement
these operations with a configurable hostname and appropriate lifetime when
the networking subsystem is rewritten. Do not patch the preserved DLL.
DNS reachability and compatibility of the replacement service are unverified.

## Entry points and wire-message helpers

`10003b10` (`NetworkSubsystemInitialize`) handles `-record` and `-listen`,
registers network console variables and `serlist`, `listen`, `maxplayers`,
allocates connection records and a `0x2000` size buffer, and initializes
available transport drivers. Its alternative branch initializes local buffers.
Exact object ownership, all flag meanings and teardown remain open.

`10002e60`, registered as `serlist`, starts discovery and schedules callbacks;
the complete discovery protocol is not yet mapped.

### Driver and socket lifecycle

Static constructors at `10004432` and `1012d0f0`, currently outside
Ghidra-defined functions, write vtable pointers `101563a0` and `1015bcc8`
into objects `101a3320` and `103b1a68` respectively. The former appears in
the transport driver pointer table at `10193b08`; the latter is reached
through `10193b2c` for hostname resolution. These are distinct interfaces.
The following target lists are raw 32-bit pointer slots, not verified method
signatures. Several targets are not currently defined as Ghidra functions,
including the first transport slot and Winsock slot `+0x38`.

| Transport vtable offset | Target | Observed call context |
|---|---|---|
| `00` | `10004890` | Initialization; `-1` denotes failure (`10003b10`). |
| `04` | `10004960` | Called with `1` when listening enabled (`10003b10`). |
| `08` | `10005430` | Called with `1` and `0` in scheduled discovery callbacks (`10002f30`, `10002ff0`). |
| `0c` | `10005d50` | Not yet analyzed. |
| `10` | `10005cf0` | Not yet analyzed. |
| `14` | `10004f20` | Poll for connection candidate (`10003920`). |
| `18` | `100044c0` | Get-message dispatch (`10003a30`). |
| `1c` | `10004460` | Not yet analyzed. |
| `20` | `10004940` | Close/cleanup candidate called with socket (`100039f0`). |
| `24` | `10004900` | Driver shutdown candidate (`10003db0`). |
| `28` | `100059d0` | Not yet analyzed. |
| `2c` | `10005490` | Master-related operation (`10003470`). |
| `30` | `100054a0` | Master-related operation (`10003500`). |
| `34` | `100054b0` | Not yet analyzed. |
| `38` | `10005670` | Called by `100036d0`; purpose unresolved. |

Winsock LAN vtable `1015bcc8` slots `00..48` point respectively to
`1012d500`, `1012d760`, `1012d940`, `1012d990`, `1012da50`, `10003b00`,
`1012da80`, `1012dad0`, `1012dc00`, `1012db80`, `1012dc40`,
`1012dc80`, `1012dd00`, `1012dd70`, `1012ddf0`, `1012df30`,
`1012df70`, `1012df90`, `1012da20`. Slot `+0x38` is the address
resolution call used by the master-host code. Further pointers follow; the
table extent and the precise contracts of every slot remain unresolved.
Static pointer values and call sites do not prove which drivers execute.

#### Recovering missing Ghidra functions

The vtable targets `10004890` and `1012d500` are already disassembled in the
annotated project, but Ghidra has not defined them as functions. Their only
recorded incoming references are vtable data entries; indirect references can
be missed by automatic function discovery. This is a plausible explanation,
not proof of the particular analyzer failure. Both start with actual code.

On a **separate, newly imported, `-noanalysis` disposable project**, the
guarded `scripts/RecoverNetworkFunctions.java` successfully created
`10004890..100048fd` and `1012d500..1012d756`; a second run skipped both.
`scripts/InspectRecoveredNetwork.java` successfully decompiled both in that
project. These are candidate boundaries, not fully validated signatures or
proof that they are safe to apply to the existing annotated database. The
disposable decompiler output is especially limited by absent analysis/types.
Static output suggests `10004890` initializes LAN drivers via their slot
zero, and `1012d500` initializes Winsock, parses `-udpport`, and uses
`0x720f` (29199) if absent. Verify these against assembly and the annotated
database, including control-flow targets and all failure paths, before relying
on them; port 29199 is distinct from master port 29660.

The connected MCP interface has no function-creation operation and the live
project is held by its analysis server. Do not open it concurrently in a
second writer or replace it with a fresh import: that risks losing prior
annotations. After safely saving and closing the live server/project, back
up the existing project and run the recovery script on that existing project,
or run it in the already-open GUI via Script Manager. Inspect the inferred
bodies for overlap/conflicts before saving. The script checks the baseline
SHA-256, image base, entry bytes, and existing containing functions; it does
not check every instruction or guarantee correct boundaries. Reopen/reconnect
the analysis server afterward. Continue with other vtable entries only after
reviewing their boundaries individually; no automatic bulk recovery is implied.

`10002890` takes a socket from the network object's free list `+0x30`, links
it to the active list `+0x34`, clears socket `+0x20`, stores the current
driver index at `+0x2c`, and initializes several embedded buffers.
`10002a20` moves a socket back to the free list and sets `+0x20` to one;
the error callback for a missing socket has not been tested for return.
`10003a30` rejects a null or inactive socket, resets the embedded
`ShineSizeBuffer` at `+0x8154`, and calls that driver's slot `+0x18`.
`100039f0` calls slot `+0x20` and recycles an active socket;
`10003db0` iterates active sockets and calls slot `+0x24` for initialized
drivers. Lifetime and mutation of the active list during shutdown require
assembly-level review.

### Local handshake candidate

When `DAT_103b1a60 == 0`, `10003920` calls `100037c0`, which reads a
local staging buffer: it accepts a 32-bit `-1`, byte `1`, NUL-terminated
`SHINE`, byte `3`, then a signed 16-bit value. On successful allocation it
sets socket fields `+0x2a198` to `0x302` and `+0x2a19a` to that value,
and stages a response consisting of `-1`, byte `0x81`, and 16-bit `0x302`
through `10003730`. This is a local-buffer branch; it is **not** by itself
proof that the same bytes occur on the wire. The serializer's bit alignment
and byte order, malformed inputs and other handshake paths remain open.

| Address | Ghidra function | Evidence / qualification |
|---|---|---|
| `10001070` | `NetworkMessageWriteBits` | Writes low bits LSB-first. Checks at least four bytes of remaining capacity before writing regardless of width; signed-width/error quirks need an oracle. |
| `10001170` | `NetworkMessageWriteByte` | Named wrapper, underlying behavior requires detailed review. |
| `10001190` | `NetworkMessageWrite16Bits` | Named wrapper, requires detailed review. |
| `100011b0`, `100011d0` | `NetworkMessageWrite32Bits_*` | Two named wrappers, distinction requires review. |
| `100011f0` | `NetworkMessageWriteString` | Writes NUL-terminated text, fatal check for length above `0x7ff`; a nonzero bit offset causes an additional `used` increment before writing. |
| `10001340` | `NetworkMessageReadBits` | LSB-first, no internal bounds check; existing Ghidra analysis notes a peculiar signed-mode branch. Verify machine behavior before implementing. |
| `10001410`, `10001440`, `10001470` | `NetworkMessageReadSignedByte`, `ReadUnsignedByte`, `ReadSigned16` | Wrappers; byte reader has a bounds check, but do not assume all wrappers do. |
| `100014a0`, `100014d0` | `NetworkMessageRead32`, `ReadFloat32` | Named wrappers; floating-point representation and failure paths need review. |
| `10001510` | `NetworkMessageReadString` | Returns a shared static buffer, overwritten by subsequent calls; alignment adjustment and direct unchecked bit reads are important. |
| `10001570` | `NetworkMessageReadFixed24` | Existing Ghidra analysis: signed 16-bit component plus unsigned byte / 256, returned via x87; component failure paths are independent. |
| `10001600` | `NetworkMessageParseDeltaObject` | Delta-object parser; schema, bounds, and ownership unreviewed. |
| `10001990` | `FUN_10001990` | Table-driven delta writer; see below. |
| `10002840` | `NetworkStoreCurrentTimestamp` | Startup timestamp helper; clock semantics require review. |

These are known candidates, not a complete list. In particular client and
server message parsing, delta writing, scheduling, driver calls and game
protocol functions remain to be inventoried.

### Delta-object encoding (static evidence)

Writer `10001990` and parser `10001600` iterate 54 descriptors at
`10168838..10168b97`, 16 bytes each. The writer emits a 10-bit object number,
then removal/change control bits; when fields change, a five-bit selector
chooses a mask-table entry or selector `31` signals an explicit 54-bit mask
(six eight-bit chunks and six final bits). Each descriptor supplies an object
offset, width and flags used for comparison and encoding. A zero width takes
a float-like path with a one-bit selector and either a biased 13-bit integer
or raw 32 bits. The parser copies 44 dwords for unchanged objects and clears
44 dwords for removals. The writer's object-number validation differs in its
upper-bound expression from the parser's; don't normalize that difference
without assembly/oracle verification. Descriptor field names, lookup tables,
writer/parser edge cases, and the full object schema remain open.

## Data structures

`ShineSizeBuffer` is an existing Ghidra struct, 32 bytes in this 32-bit
binary. It is also used outside networking; pointers below are 32-bit:

| Offset | Field | Evidence |
|---|---|---|
| `00` | `allow_overflow` | Existing size-buffer analysis. |
| `04` | `overflowed` | Set by `WriteBits` when capacity check fails. |
| `08` | `data` | Backing byte pointer. |
| `0c` | `capacity` | Byte capacity. |
| `10` | `used` | Used byte count. |
| `14` | `read_byte_position` | `ReadBits` increments on entry to a new byte. |
| `18` | `bit_offset` | Shared read/write bit cursor modulo eight. |
| `1c` | `read_overflow` | Set by the signed-byte reader on past-end read. |

The network receiver has a `ShineSizeBuffer` at `+0x10`, a linked list of
allocated `0x2a1a0`-byte connection records at `+0x30`, and fields involved
in master resolution at `+0x92c` and `+0x930..0x93f`. These are partial
observations, not a validated complete CNet or socket layout. Record fields,
ownership, virtual tables, packing, and protocol wire structures remain
unresolved; don't manufacture complete structs from sparse offsets.
The Ghidra type `ShineSocketPartial` records only the observed socket
allocation size `0x2a1a0`, list pointer, inactive flag, driver index, and
embedded buffers `+0x4114` and `+0x8154`, with explicit unknown padding.
`10003ac0` appends to the former; labeling it outgoing is tentative.

## Transport discovery and remaining work

`1012d2f0` dynamically loads `wsock32.dll` and resolves socket functions
including `recvfrom`, `sendto`, `socket`, name resolution and byte-order
conversion. It returns false for command-line substrings `-notcp` or `-NOTCP`,
or a missing DLL/function. Therefore absence of static Winsock imports does
not imply absence of networking. Error-path cleanup and flags require review.
Strings also identify `CNetLanWINSOCK` initialization, listen, broadcast and
address resolution, and a `CNetDriverDgrm` read path; some references land
outside Ghidra-defined functions, so the current function inventory is not
complete.

Next: repair/inspect those undefined code ranges, inventory driver vtables and
all their methods; trace socket allocation, polling, send/receive, error and
cleanup paths; recover record layouts, message formats, byte order, limits,
and lifecycle; enumerate client/server protocol handlers; then validate with
isolated controlled DLL-oracle and packet tests. Document each result with
its evidence and unknowns, rather than treating name/string matches as proof.
