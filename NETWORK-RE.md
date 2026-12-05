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
| `10001570` | `NetworkMessageReadFixed24` | Named fixed-point reader; scaling and signedness need review. |
| `10001600` | `NetworkMessageParseDeltaObject` | Delta-object parser; schema, bounds, and ownership unreviewed. |
| `10002840` | `NetworkStoreCurrentTimestamp` | Startup timestamp helper; clock semantics require review. |

These are known candidates, not a complete list. In particular client and
server message parsing, delta writing, scheduling, driver calls and game
protocol functions remain to be inventoried.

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
