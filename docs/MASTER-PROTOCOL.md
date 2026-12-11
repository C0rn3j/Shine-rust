# Master-server protocol research

Research notes, not a complete interoperability specification. An experimental
implementation is described in `MASTER-SERVER.md`. This concerns server discovery and
registration, distinct from hosting an actual game session. Evidence is
the selected 32-bit `ShineEng.dll` SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
and the user's packet examples. Addresses are Ghidra virtual addresses, image
base `10000000`. Static inference does not establish observed traffic.

## Evidence and conventions

The user observed UDP LAN discovery to `255.255.255.255:29199`:
`ff ff ff ff 02 53 48 49 4e 45 00 03`; and an Internet-list request from
port 29200 to port 29660: `ff ff ff ff 5e 00 00`. They also supplied the
status packet recorded in `NETWORK-RE.md`. No full PCAP or response capture
was supplied originally. The later `captures/htt_search_n_start_game_with_Bot.pcapng`
shows repeated `ff ff ff ff 5e 00 00` queries and empty replies
`ff ff ff ff 5f 00 00 00 00 00`, followed by status packets and an
11-byte `0x5d` shutdown packet. The capture does not show a nonempty
list response; the identity or implementation of the responding master is
not established from the capture alone. Do not treat reconstructed nonempty
response formats as tested fixtures.

The capture's SHA-256 is
`f8ba311cfd311d44ab420cf670dc9d4847eabd0bc85809af360547beaa8a437a`.
A subsequent live query of `htt.rys.rs:29660` returned one nonempty `0x5f`
page followed by an empty page at cursor 1, matching the experimental
serializer and query tool. This is evidence about the currently running
service, not independent evidence about the historical master. The listed
game endpoint did not respond to the tool's `0x60` probe in two seconds.

The bit writer `10001070` and reader `10001340` operate LSB-first. When
byte-aligned, multi-byte values are consistent with little-endian writes,
as illustrated by the user's status packet's `0f 72` for port 29199.
String routines are NUL-terminated but have unusual alignment behavior:
they increment the byte position on a nonzero bit offset, so do not
generalize ordinary byte-stream alignment to arbitrary game packets.
An IPv4 address is copied through 32-bit values and OS address structures;
preserve the exact four bytes when correlating captures rather than guessing
an integer's host/network byte order. String character encoding is unknown.

## Message inventory

| Type | Direction / role | Evidence |
|---|---|---|
| `0x5c` | Game host to master, status/publication candidate | Writer `1012d780`; user-supplied packet. |
| `0x5d` | Game host to master, removal candidate | Writer `1012d8b0`, called through `10003500` during `ShutdownServerClients`; no capture. |
| `0x5e` | Browser to master, list request | Writer `100054b0`; user-supplied packet. |
| `0x5f` | Master to browser, list response | Client receive parser `10005670`; no response capture. |
| `0x60` | Browser to listed game server, timing probe candidate | Sender `10005580`; one per entry at >=2000 ms intervals. |
| `0x61` | Game server to browser, probe echo | Assembly `10004bc8` changes byte 4 of received `0x60` packet and sends the received buffer and length back. |
| `0x02` / `0x83` | LAN broadcast discovery / server response | `10004f70`, server handler `100049a0`; user supplied request capture. |
| `0x01` / `0x81` | Game connection handshake | `10005b50`, `100049a0`, `100059d0`; separate from master protocol. |

These are known handlers, not an exhaustive type list.

## Status and removal

Both `1012d780` and `1012d8b0` write sentinel `-1`, type, a 32-bit value
from Winsock object `+0x1a4`, and the low 16 bits of configured port
`+0x1a0`. The first value is populated by local `gethostbyname` lookup; it
may therefore be a private address behind NAT and is not necessarily the
public source address. How a replacement master should reconcile those
addresses is a design/validation question, not established behavior.

`0x5c` then writes two NUL strings (hostname, map/source candidate), five
bytes (client count candidate, maximum candidate, constant `3`, return from
`1004f030`, another global-derived value). `0x5d` stops after the port.
Publication occurs in several server lifecycle paths and periodically;
timeouts, retry cadence, duplicate registrations, NAT policy and removal
semantics are not established. The send wrapper treats `WSAEWOULDBLOCK` as
zero and callers test only `!= -1`, so success does not prove delivery.

## Browser request and response

`100054b0` sends `-1`, `0x5e`, then the low 16 bits of global `1019cff8`.
Initialization `10003590` sets this state to zero. The client binds a
nonblocking IPv4 UDP socket by trying ports 29200 through 29455, stopping
at the first successful result. Master destination port is 29660.

`10005670` handles a datagram whose decoded 32-bit sentinel is `-1` and
type is `0x5f` as follows. This is the **order of reader calls**, not a
runtime-validated serializer:

1. Read an unsigned byte, then convert its low byte to signed `i8`. `-1`
   (wire `ff`) returns an error. Positive values are loop counts; values
   `80..fe` become negative and do not enter the loop.
2. Read a signed 16-bit value. If it is less than current `1019cff8`, the
   branch does not parse the entries or update the final value.
3. For each positive-count entry, read, in this order:
   - NUL string, copied to entry `+0x00`;
   - NUL string, copied to entry `+0x40`;
   - one byte read and discarded;
   - two bytes stored as dwords at `+0xc0`, `+0xc4`;
   - a 32-bit value copied to address structure at `+0xd4`;
   - signed 16-bit value passed to `htons` and stored as address port;
   - two bytes stored as dwords at `+0xe0`, `+0xe4`.
4. Read a final signed 16-bit value and assign it to `1019cff8`.

The first two strings and count fields are displayed by browser UI code
`1002ff70`, which supports hostname/map and player-count interpretations,
but their authoritative meanings and the discarded byte are unresolved.
The relationship between the leading and trailing 16-bit values and
pagination, message ordering, terminal marker and retransmissions needs
capture or a controlled client oracle. No exact `0x5f` response fixture is
yet justified.

The client checks whether its current record count is already at capacity
before entering the `0x5f` loop; the shown code does not visibly check
remaining capacity for each advertised entry. It also copies parsed strings
without an evident destination-length bound and its string reader directly
uses an unchecked bit reader. Do not imitate these hazards in a future Python
server, and test malformed packets only in a controlled environment. The
`0x5f` branch has no evident source-address comparison in this routine;
that observation is not a comprehensive security audit.

## Probe and game-channel boundaries

`10005580` builds `-1`, `0x60`, and a 32-bit value from `1034d830`, and
sends it to each list-entry address when unsigned `GetTickCount` subtraction
reaches 2000 ms. Server handler `100049a0` changes byte offset 4 to `0x61`
and echoes the received datagram. The browser's `0x61` branch uses address
comparison `1012df30`: it requires matching family, IP **and port**, then
reads a 32-bit float and computes a timing value. Contrast other callers
that accept a matching IP even if port differs. Timing units and exact
float serialization remain to validate.

The actual game connection is a separate, larger protocol. `10005b50` sends
sentinel, byte `1`, `SHINE\\0`, byte `3`, and a local port word. Server
handler `100049a0` allocates a separate socket and sends `0x81` plus a port;
`100059d0` processes a response and connects to the game socket.
Subsequent game-channel processing `100040f0` conditionally transforms the
packet through `10004310`, then reads two 32-bit sequence/ack candidates and
a 16-bit value; it rejects a nonincreasing low-30-bit sequence and a
mismatched socket field. High-bit flags, transforms, retransmission and
payload schema are not yet sufficiently mapped for a game server.

## Next validation

Capture a complete registration, list query/response (zero, one and several
entries, plus pagination), probe/echo and shutdown against a controlled server;
record IPs, ports, timings and raw bytes. Compare against original-DLL
writer/reader oracles, including nonempty strings, signed boundaries,
truncation and alignment. Keep master-list work separate from game-session
protocol work and retain bounded, safe parser behavior in a future Python
implementation.
