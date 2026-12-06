# Networking reverse engineering

This is a **partial, static-analysis ledger**, not an exhaustive map of all
networking functions or structures. Addresses are virtual addresses in the
32-bit `ShineEng.dll` with SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`;
subtract `0x10000000` for RVA. Names below are Ghidra names or descriptive
labels, not necessarily original symbols. User-supplied packet observations
are distinguished below; they have not been independently reproduced.

For the future Python master-server effort, see `MASTER-PROTOCOL.md` for a
message-oriented evidence ledger and the user's supplied traffic examples.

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

The launcher replaces this string in the loaded baseline DLL with `htt.rys.rs`
by default, after hash and original-byte checks; the DLL on disk is unchanged.
Set `SHINE_REPLACE_MASTER_HOST=0` to retain the original hostname. If checks or
page protection changes fail, the original hostname remains active. A future
network rewrite should make the hostname configurable. DNS reachability and
compatibility of the replacement service are unverified.

### Master publication call chain

Transport entries `10005490` and `100054a0` are tail-jump forwarding stubs:
they load the LAN driver from `10193b2c` and dispatch its vtable slots
`+0x4c` and `+0x50`. The selected Winsock table points those slots at
`1012d780` and `1012d8b0`. Both pass master address `1019d008` (network
object `1019c6d8 + 0x930`) and socket `Winsock this+0x1c0` to LAN vtable
`+0x20`, returning whether that call returned something other than `-1`.

The status writer at `1012d780` resets the shared size buffer then calls the
message writers, in order, with:

1. 32-bit `-1`, byte `0x5c`;
2. 32-bit value at `Winsock this+0x1a4` (populated from local hostname
   resolution), 16-bit value at `this+0x1a0` (configured port);
3. strings at `101687ac` (hostname) and `10337a30` (map/source candidate);
4. bytes from `1019c6d8` (client-count candidate), `102a7b90` (maximum
   client-count candidate), literal `3`, return from `1004f030`, and the
   value at offset `0x50` of the pointer at offset `0x48` of
   `DAT_102a83e4`.

The shorter writer `1012d8b0` writes only `-1`, `0x5d`, the same local
address dword and port word. `10003500` is called during
`ShutdownServerClients`, supporting—but not proving—the interpretation of
`0x5d` as removal. `10003470` occurs on client acceptance, removal and
periodically in a server frame; this supports status publication for `0x5c`.
The code uses shared global buffers, and names, exact payload bytes and
behavior on overflow require further verification. No server traffic was
captured.

### User-supplied traffic observations

The user supplied these RE notes; capture environment and full packet metadata
were not provided, and we have not independently reproduced them:

* LAN discovery: UDP destination `255.255.255.255:29199`, payload
  `ff ff ff ff 02 53 48 49 4e 45 00 03`.
* Internet server-list request: UDP source port `29200` to destination
  `29660`, payload `ff ff ff ff 5e 00 00`.
* Server registration/status candidate, hostname `Luxuria`:
  `ff ff ff ff 5c c0 a8 01 0a 0f 72 4c 75 78 75 72 69 61 00 62 6c 61 64 65 00 00 10 03 02 00`.

The last capture is consistent with the static `1012d780` writer: after
`0x5c`, `c0 a8 01 0a` corresponds to `192.168.1.10`, `0f 72` to 29199
in the observed byte order, then `Luxuria\0`, `blade\0`, and five bytes
`00 10 03 02 00`. Exact meanings of the last two bytes are still unknown.
This correspondence is limited to this supplied sample; no implementation or
generalized byte-order claim follows without further tests.

### Internet listing and UDP sockets

The vtable-only code beginning `100054b0` supplies the observed `0x5e`
request. Its function was recovered in the annotated project. Assembly shows it opens a
LAN socket through slot `+0x48` if no list socket exists, allocates a socket
record with `10002890`, writes `-1`, byte `0x5e`, then the low 16 bits of
`DAT_1019cff8`, and sends to master address `1019d008` through LAN slot
`+0x20`. `10003590` initializes that global to zero, consistent with the
captured final `00 00`. The variable is subsequently updated by response
parsing; its exact protocol meaning remains unknown.

Winsock slot `+0x48` targets `1012da20`: it obtains `0x7210` (29200) from
`100041e0` and tries the LAN open/bind slot `+0x0c` at base plus `0..255`,
stopping at the first return other than `-1`. Slot `+0x0c` (`1012d990`)
creates an IPv4 UDP socket, sets nonblocking mode and binds to `INADDR_ANY`
with `htons(port)`. This explains the user's observed source port 29200 when
that first attempt succeeds; a different available port may be chosen. Both
socket-opening functions now have definitions in the annotated project.

Slot `+0x20` (`1012dc00`) calls dynamically resolved `sendto` with a 16-byte
destination. It maps Winsock error 10035 (`WSAEWOULDBLOCK`) to zero, leaving
other errors at `-1`. The `return != -1` checks in the master routines
therefore also treat would-block as success; they do not prove delivery.

The vtable-only receive path at `10005670` first calls `10005580`, then
receives on the list socket through slot `+0x1c`. With sentinel `-1`, it
branches on `0x5f` and `0x61`. The `0x5f` branch reads a signed byte count,
compares a read 16-bit value with `DAT_1019cff8`, and for each positive count
reads two strings, several bytes, an address dword and a port, and fills
`0xf0`-byte list entries. It reads a final 16-bit value into
`DAT_1019cff8`. `0x61` compares the source against list-entry addresses and
updates an entry timing field from a read float. The `0x5f` branch shown
does not visibly compare source address with the master address; check the
entire receive path and runtime before drawing security conclusions. String
length, per-entry capacity checks, signedness and truncation behavior also
need closer review.

`10005580` sends `-1`, `0x60`, and a 32-bit value from `1034d830` to each
list entry after at least 2000 ms according to unsigned `GetTickCount`
subtraction; it stores a new tick after attempting the send. The `0x60` /
`0x61` timing interpretation is an inference from this and the receive
branch, not a validated packet exchange.

## Entry points and wire-message helpers

`10003b10` (`NetworkSubsystemInitialize`) handles `-record` and `-listen`,
registers network console variables and `serlist`, `listen`, `maxplayers`,
allocates connection records and a `0x2000` size buffer, and initializes
available transport drivers. Its alternative branch initializes local buffers.
Exact object ownership, all flag meanings and teardown remain open.

`10002e60`, registered as `serlist`, starts discovery and schedules callbacks;
the complete discovery protocol is not yet mapped.

`10004f70` implements part of LAN discovery: its disassembly shows message
writer calls with 32-bit `-1`, byte `2`, string `SHINE`, byte `3`, followed
by LAN vtable slot `+0x24`. Its receive loop uses slot `+0x1c`, accepts
32-bit `-1` and byte `0x83`, and reads strings and bytes into a table of
`0xf0`-byte entries. `10005430` stops iterating when the count reaches 8.
The branch controlling request transmission and exact packet layout need
verification; Ghidra's decompiled stack arguments are unreliable here.

### Driver and socket lifecycle

Static constructors at `10004432` and `1012d0f0`, currently outside
Ghidra-defined functions, write vtable pointers `101563a0` and `1015bcc8`
into objects `101a3320` and `103b1a68` respectively. The former appears in
the transport driver pointer table at `10193b08`; the latter is reached
through `10193b2c` for hostname resolution. These are distinct interfaces.
The following target lists are raw 32-bit pointer slots, not verified method
signatures. The known target entries now have Ghidra function definitions;
their inferred bodies and calling conventions still need individual review.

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

The vtable targets `10004890` and `1012d500` were disassembled in the
annotated project, but Ghidra had not defined them as functions. Their only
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

After the analysis server was disconnected, the script was tested on a copy
of the annotated project and then run on the original project. Both candidate
functions were created with the same boundaries and successfully decompiled
after a read-only reopen. The inferred signatures and full control flow still
need review. A pre-change backup is at
`/tmp/opencode/htt-ghidra-backup-5lrKoK92/` (temporary storage).
The script checks the baseline SHA-256, image base, entry bytes, and existing
containing functions; it does not check every instruction or guarantee
correct boundaries. Continue with other vtable entries only after reviewing
their boundaries individually; no automatic bulk recovery is implied. Never
open the project concurrently in a second writer or replace it with a fresh
import: that risks losing annotations.

`scripts/RecoverNetworkVtableFunctions.java` is the next recovery batch.
It covers 27 entries in the known transport and LAN vtables, including one
already defined in the tested copy; this is not a complete network inventory.
On the copied annotated project, preview found 26 candidates, apply created
those 26, and a read-only reopen found all 27 entries already defined.
It checks the DLL hash, image base, individual table slots, entry prefixes
and inferred body start/end; existing containing functions are skipped.
Each candidate uses a separate transaction: if a later candidate fails,
earlier successful changes may remain, so review output and the project.
Candidate bodies, tail calls and signatures still require manual review.
After the MCP was disconnected, the live project's preview matched the
copy: 26 candidate functions created, one existing target skipped. A
read-only reopen verified all 27 entry points and expected start/end bounds.
Pre-change project backup: `/tmp/opencode/htt-vtable-backup-eMxfFYHe/`
(temporary storage).

After the MCP/project is closed, back up the existing project and run a
headless preview with no script argument; use `apply` only after reviewing
the results. Reconnect afterward. Do not rely on headless process exit status
alone: check for Ghidra script errors, `PREVIEW` / `CREATED` / `SKIP` lines,
and successful project save.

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
