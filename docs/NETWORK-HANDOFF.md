# Networking RE handoff

## Scope and state

The user wants networking functions and structures reverse engineered and
documented in Ghidra. An experimental Python **master server** now exists;
see `MASTER-SERVER.md` for assumptions. Hosting a gameplay server is a separate, larger protocol.
This investigation is incomplete: don't mistake descriptive names or
candidate structures for exhaustive coverage or validated ABI.

Canonical target is the open 32-bit Windows `ShineEng.dll`, SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`,
image base `10000000`, project `Hired team trial gold`. Ghidra had 4,880
functions after 26 vtable targets were recovered. Those inferred function
bodies and signatures still need review. The live MCP project may need a
normal save/clean shutdown to persist the latest annotations; do not assume
an unsaved snapshot or open a second writer while it is active.

`NETWORK-RE.md` has static evidence, partial structures, discovery, driver
tables and recovery details. `MASTER-PROTOCOL.md` records user-supplied
traffic, the client-side parsing/writing evidence, and open protocol issues.
The user supplied packet bytes, not a PCAP; they have not been independently
reproduced. Do not fabricate fixtures for unknown server replies.

## Ghidra annotations added

Names are analysis labels, not recovered source symbols; `Candidate` marks
especially uncertain roles. Addresses below are stable identifiers.

| Address | Ghidra name |
|---|---|
| `10001990` | `NetworkMessageWriteDeltaObject` |
| `10002890` / `10002a20` | `NetworkAllocateSocketRecord` / `NetworkFreeSocketRecord` |
| `10002d20` / `10002db0` | `NetworkRunScheduledCallbacks` / `NetworkScheduleCallback` |
| `10002e60` | `NetworkStartServerDiscoveryCommand` |
| `10003470` / `10003500` | `NetworkPublishMasterStatus` / `NetworkPublishMasterShutdownCandidate` |
| `10003590` | `NetworkBeginMasterListQuery` |
| `100037c0` | `NetworkPollLocalConnectRequest` |
| `10003920` / `100039f0` / `10003a30` | `NetworkPollNewConnection` / `NetworkCloseSocketRecord` / `NetworkReceiveSocketMessage` |
| `10003db0` | `NetworkSubsystemShutdown` |
| `100040f0` / `100041e0` | `NetworkValidateGameMessageHeader` / `NetworkGetClientPortBase` |
| `10004460` / `100044c0` | `DatagramSendGameMessage` / `DatagramReceiveGameMessage` |
| `10004890` / `100049a0` | `DatagramDriverInitialize` / `DatagramPollDiscoveryAndConnect` |
| `10004f70` / `10005430` | `DatagramPollLanDiscovery` / `DatagramPollLanDriversDiscovery` |
| `100054b0` / `10005580` / `10005670` | `NetworkRequestMasterList` / `NetworkProbeListedServers` / `NetworkPollMasterListResponses` |
| `100059d0` / `10005b50` | `DatagramPollConnectReply` / `DatagramSendConnectRequest` |
| `1012d2f0` / `1012d500` / `1012d760` | `WinsockLoadFunctions` / `WinsockLanInitialize` / `WinsockLanShutdown` |
| `1012d780` / `1012d8b0` | `WinsockSendMasterStatus` / `WinsockSendMasterShutdownCandidate` |
| `1012d990` / `1012da20` | `WinsockOpenBoundUdpSocket` / `WinsockOpenClientPortRange` |
| `1012dad0` / `1012dc00` / `1012df30` | `WinsockReceiveDatagram` / `WinsockSendDatagram` / `WinsockCompareIpv4Address` |

Globals `1019cff0`, `1019cff4`, `1019cff8`, `1019cffc`, `1019d000`,
`1019d008` were labeled `g_masterListEntries`, `g_masterListSocket`,
`g_masterListCursorCandidate`, `g_masterListEntryCount`,
`g_masterListEntryCapacity`, `g_masterServerAddress`.

Ghidra types: existing `ShineSizeBuffer` and `ShineSocketPartial` now have
additional field comments; new `ShineIpv4AddressPartial` (16 bytes) and
`ShineMasterListEntryPartial` (`0xf0` bytes) encode observed 32-bit layouts.
The list-entry string region sizes are inferred from offsets, **not** proven
copy limits. Count semantics, two trailing bytes, unknown padding, object
ownership, and many socket fields remain unknown. The types were defined,
not asserted as complete wire structs or applied to all data/variables.

## Key next work

1. Inspect remaining vtable methods and message paths; add evidence-based
   names/comments, signatures and layouts only after validating assembly.
2. Obtain controlled captures of full `0x5e`/`0x5f` exchanges, empty and
   nonempty lists, pagination, status refresh, `0x5d` shutdown and `0x60` /
   `0x61` probing. Cross-check with original-DLL reader/writer oracles.
3. Investigate bounds, source checks, timing, NAT/address choice, retry and
   encoding; preserve client quirks in analysis but design future Python
   server parsers safely. Clarify `0x5f` cursor and termination.
4. Separately map gameplay handshake, sequence/ack, conditional packet
   transform `10004310`, payloads and reliability before claiming a Python
   game server is feasible.

The launcher redirects the baseline DLL's master hostname in process memory to
`htt.rys.rs` by default, with hash and byte guards and a
`SHINE_REPLACE_MASTER_HOST=0` opt-out. The DLL on disk is not modified;
configurability remains future work.

## Workspace and preservation

At this handoff, `NETWORK-RE.md` and `scripts/UpdateNetworkRecoveryComments.java`
have staged and unstaged changes; `MASTER-PROTOCOL.md`,
`scripts/RecoverNetworkVtableFunctions.java`, and this file are untracked.
The last attempted commit failed because the configured GPG signing key was
unavailable; do not bypass the user's signing configuration silently.
The old Ghidra backups under `/tmp/opencode/htt-*-backup-*` are temporary,
not durable or a substitute for saving the annotated project.
