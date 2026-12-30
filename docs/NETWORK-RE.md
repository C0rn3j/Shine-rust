# Networking reverse engineering

This is a **partial, static-analysis ledger**, not an exhaustive map of all
networking functions or structures. Addresses are virtual addresses in the
32-bit `ShineEng.dll` with SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`;
subtract `0x10000000` for RVA. Names below are Ghidra names or descriptive
labels, not necessarily original symbols. User-supplied packet observations
are distinguished below; they have not been independently reproduced.

## NAT handshake investigation and implementation boundary

The supplied paired captures `captures/connect_to_peter_attempt1_my_side.pcapng`
and `captures/connect_to_peter_attempt1_his_side.pcapng` show a request from
client local UDP 29201 arriving at the host from public UDP 7025. The host
responds from its local UDP 29202 with `ff ff ff ff 81 12 72`; no acceptance
appears in the client capture. Browser probes and replies use listener port
29199. The user reports that ZeroTier works. Packet capture filtering and
intermediate NAT/firewall behavior cannot be established from these captures
alone.

`src/network.rs` provides portable candidates for the port-base getter and
IPv4 comparator, plus well-formed legacy request/accept packet helpers and
tests against the captured bytes. The packet decoders deliberately reject
malformed packets and do not claim equivalence to DLL malformed-input paths.
These packet helpers are not reimplementations of the stateful handshake
dispatcher, client send/poll functions, socket allocation, retries, or message
transport. They do not fix NAT. The packet helpers have
not been compared with a DLL oracle or tested in live multiplayer.

Follow-up: `scripts/test-network-channel.py` stages the selected DLL and
launcher under Wine, verifies the DLL hash and function entry bytes, and
compares three portable reliable-channel decisions against the original on
12,000 synthetic socket states. It also checks the port-base getter, compares
the IPv4 comparator on synthetic sockaddr values with different padding, and
exercises the original port scanner through a synthetic vtable at first,
middle and last success, zero-valued socket, and exhaustion. These are sampled
DLL oracle comparisons, not live socket or interactive game tests. The
scanner's open operation is supplied by a callback; the binder is not
hooked. The reliable-send decision
uses a signed comparison and compares raw reliable flag values, not normalized
booleans. Relevant Ghidra functions now have pre-comments documenting these
observations.

The launcher now installs default-on Rust ABI bridges at five independently
guarded direct calls: `3af5` (no pending reliable bytes), `3f08` and `1a83e`
(reliable send decision), `556b6` (queued/pending), and `12da2b` (port base).
Set `SHINE_REPLACE_NETWORK_HELPERS=0` to disable these call-site replacements.
The original function entries and other/indirect calls remain unchanged. The
launcher checks the baseline DLL hash, compares the bridges against DLL samples,
and verifies each site's original CALL bytes before patching it. Each call
is installed independently: a failure can leave other sites replaced and is
logged; there is no batch-atomic installation. Wine tests verify targets in
default and opt-out modes and execute the patched no-pending wrapper and
port scanner. They do not execute the enclosing gameplay callers for the
other three sites. Interactive multiplayer remains untested.

The Winsock LAN driver's port-scan vtable slot at RVA `15bd10` is also
default-on through a Rust thiscall bridge; `SHINE_REPLACE_NETWORK_PORT_SCAN=0`
opts out independently. The bridge calls the actual driver's virtual bind
callback for each candidate and stops on the first result other than -1.
The DLL hash, original vtable pointer, and sampled DLL comparison are checked
before installation. The slot is replaced, not the original function entry:
direct calls and other drivers remain unchanged. Consequently the separate
port-base call-site replacement at `12da2b` is used when the original
scanner runs, not by the replacement scanner. Wine tests execute the
installed vtable slot against a mock driver with all combinations of scanner
and helper opt-outs; no real bind or interactive multiplayer has been tested.

The Wine oracle also exercises the original `WinsockReceiveDatagram`
(`1012dad0`) and `WinsockSendDatagram` (`1012dc00`) using temporary,
restored synthetic Winsock callback pointers in the isolated process. It
checks socket/buffer/address forwarding, flags zero, address length 16,
error-callback invocation, and results for -2/-1/0/1/64 combined with error
codes 0, 10035, 10061, and 10054. Receive maps `WSAEWOULDBLOCK` and
`WSAECONNREFUSED` to zero, while send maps only `WSAEWOULDBLOCK`; other
results are preserved. The portable Rust wrappers in `src/network.rs`
parameterize the underlying OS calls. They are not ABI adapters or hooks,
and no real socket or live game is involved in this comparison. Comments on
the corresponding Ghidra functions document the asymmetric error behavior.

`open_bound_udp_socket` is a test-only Rust candidate for `1012d990`; the
DLL oracle now also checks callback order, arguments and cleanup on creation,
ioctl and bind failures, as well as successful binding and port truncation.
It models only the meaningful sockaddr fields: the DLL's stack-allocated
sockaddr padding is not explicitly initialized. The oracle uses mock callbacks
and compares those fields rather than asserting padding equality. It does not
perform a real Winsock bind or install a bridge.

### Remaining work before a protocol change

It is not necessary to rewrite the whole network stack to experiment, but a
safe implementation needs these specific pieces:

1. Exercise the [reconstructed client connect and poll paths](../decomp/src/ShineEng/datagram.cpp)
   (`10005b50`, `100059d0`) and the server listener dispatcher (`100049a0`),
   including discovery/ping branches, duplicate requests, timing, shared
   buffers, error paths and the 32-bit thiscall/vtable contracts.
2. Model socket allocation/close ownership and server-player references so
   retries cannot leave an active player pointing at a freed record. The
   existing per-client open/send helpers are portable candidates only, not a
   complete state machine or an ABI-compatible replacement.
3. Add guarded, opt-in ABI bridges with hash and instruction verification,
   atomic installation/fallback, and comparisons against the DLL for normal,
   retry and failure paths before enabling any changed behavior.
4. Specify and test extension negotiation, loss/retry, timeouts, old-peer
   compatibility and abuse/resource limits. A listener reply advertising a
   port plus a client probe is a candidate, not a proven universal NAT fix:
   private/public port rewriting and endpoint-dependent filtering remain.
5. Test in staged local/overlay setups and with paired external packet captures,
   including unmodified peers and real routers, before claiming traversal works.

A possible later protocol extension is a listener-port reply announcing a
per-peer port, followed by a client datagram to that port and a confirmed
acceptance. This needs explicit negotiation and retry/fallback behavior for
old clients and servers; the legacy client does not implement it. A private
port advertised by the host is not necessarily the external NAT-mapped port.
Host-side firewall and NAT mapping, port rewriting, endpoint-dependent NAT,
duplicate requests, resource exhaustion, and source validation must be
addressed and tested rather than assuming this approach always traverses NAT.

For the future Python master-server effort, see `MASTER-PROTOCOL.md` for a
message-oriented evidence ledger and the user's supplied traffic examples.

## Further Ghidra analysis

### Additional 50-function batch: server objects and resource files

These are static, descriptive names rather than recovered source symbols.
The resource, hierarchy, and UI functions are shared-engine dependencies,
not identified network protocol handlers.

| Address | Name | Address | Name |
|---|---|---|---|
| 1004a190 | ServerCallActiveObjectVirtual74 | 10040140 | UIWrappedTextListScrollbarConstruct |
| 10042fc0 | UIObjectSetThreeFourWordValues2b4 | 100438c0 | UIObjectSetThreeFourWordValues2c0 |
| 100446e0 | OwnedListResetVtable | 1014b030 | LightStyleToggleAndBroadcast |
| 1014b090 | LightStyleResolveStyleFromNamedObject | 1014b310 | SoundEmitterObjectConstruct |
| 1014b390 | SoundEmitterParseVolumeAndRadiusFields | 1014b430 | SoundEmitterScalarDeletingDestructor |
| 1014b450 | SoundEmitterDestruct | 1014b460 | SoundEmitterPlayOrToggle |
| 1014b720 | SoundEmitterSelectWeightedSound | 1014b910 | GravityTriggerReadFields |
| 1014b950 | GravityTriggerResolveSavedReferences | 1014b9d0 | GravityTriggerConstruct |
| 1014ba30 | GravityTriggerParseFields | 1014bae0 | GravityTriggerScalarDeletingDestructor |
| 1014bb00 | GravityTriggerDestruct | 1014bb10 | GravityTriggerInitializeModelAndDefault |
| 1014bd30 | VoiceObjectReadFields | 1014bd70 | VoiceObjectResolveSavedReferences |
| 1014bdf0 | VoiceObjectConstruct | 1014be70 | VoiceObjectParseFields |
| 1014bee0 | VoiceObjectScalarDeletingDestructor | 1014bf00 | VoiceObjectDestruct |
| 1014ae40 | LightStyleReadFields | 1014aef0 | LightStyleParseFields |
| 1014aea0 | LightStyleConstruct | 1014af60 | LightStyleScalarDeletingDestructor |
| 1014af80 | LightStyleDestruct | 1014af90 | LightStyleInitializeAndBroadcast |
| 1014c170 | VoiceObjectPrecacheSoundAndInitialize | 1014c1c0 | HierarchyNodeConstructAndLink |
| 1014c2a0 | HierarchyNodeScalarDeletingDestructor | 1014c330 | HierarchyNodePrintTree |
| 1014c9d0 | NameEntryFreeIfNonNull | 1014ce80 | NameSubsystemShutdown |
| 1014cf90 | ResourceFileAcquireNamedCacheSlot | 1014d0d0 | ResourceFileReleaseCacheSlot |
| 1014d120 | ResourceFileClearAllCacheSlots | 1014d230 | ResourceFileOpenAndReadDirectory |
| 1014d590 | ResourceFileClearCacheSlot | 1014d630 | ResourceFileFindEntryByName |
| 1014d6b0 | ResourceFileReadEntryToCache | 1014d920 | ResourceFileReadNamedEntryToCache |
| 1014d940 | ResourceFileReadEntryIntoBuffer | 1014db60 | ResourceFileReadNamedEntryIntoBuffer |
| 1014db80 | ResourceFileGetCachedEntryBuffer | 1014dbd0 | ResourceFileGetNamedCachedEntryBuffer |

`ShineResourceHeaderPartial` describes the observed 0x14-byte SPCK header:
magic, version, an unknown word, directory count, and first directory
offset. `ShineResourceDirectoryEntryPartial` describes a **runtime** 0x60-byte
entry: 64-byte name, stored and loaded sizes, file offset, unidentified words,
compression selector, and cached-data pointer. The on-disk records read by
`ResourceFileOpenAndReadDirectory` are 0x58 bytes and are not this runtime
structure.

The directory-loading loop follows record offsets and only compares the number
of records with the header count after populating entries; no local pre-write
count bound is visible in the decompilation. The sound selector similarly
iterates an object count while writing an eight-float local array. Upstream
constraints, malformed-input reachability, and runtime impact remain
unverified.

The reconstructed [resource readers](../decomp/src/ShineEng/resource_decode.cpp)
at `0x1014d6b0` and `0x1014d940` return the declared uncompressed size on
the compressed path. Only selector 2 calls `DecodeResourceLzss` (`0x1014dd70`).
The decoder reads flags least-significant bit first and copies runs of 3–18
bytes from a 4096-byte ring. Each call initializes the first 4078 bytes
to spaces; the final 18 retain their previous contents.

The resource constructor (`0x1014cf90`) searches eight cache names
case-insensitively. A miss selects the oldest slot with bit 0 clear,
clears it and copies the new name. Both paths set bit 0 and save the
calibrated counter time as a float.

The following 56 descriptive names were added in subsequent static-analysis
passes. They include shared engine helpers, not solely networking code.

| Address | Name | Address | Name |
|---|---|---|---|
| 10003af0 | NetworkSocketHasNoPendingReliableBytesWrapper | 100078a0 | ClientAppendRecord38 |
| 1012d110 | WinsockPrintLastError | 101242f0 | CommandArgumentsGetCount |
| 10124300 | CommandArgumentsGetByIndex | 10124320 | CommandArgumentsGetRawTail |
| 10124330 | CommandArgumentsTokenize | 10124530 | CommandFindNextPrefixMatch |
| 101245a0 | CommandExecuteText | 101247b0 | CommandForwardToServer |
| 10124920 | ParseNextTextToken | 10124a70 | PathCopyWithForwardSlashes |
| 10124aa0 | PathCopyWithBackslashes | 10124d70 | SizeBufferAppendCString |
| 10124e30 | SizeBufferFindCString | 10124f60 | FileReadExactOrLog |
| 10124fe0 | FileLoadAllocatedNullTerminated | 10125060 | FormatSharedBuffer |
| 10125080 | FileOpenReadIntoOutput | 101250b0 | FileOpenReadIntoOutputWrapper |
| 10125210 | ConsoleVariableGetNumericValueByName | 10125350 | ConsoleVariableFindNextPrefixMatch |
| 10125880 | ConsoleVariableSetFloatByName | 101258b0 | ConsoleVariableSetStringValue |
| 10125ad0 | ConsoleVariableSetFloatValue | 10125b10 | ConsoleVariableMarkModified |
| 10125b50 | ConsoleVariableUnlinkFromLists | 101262c0 | ConsoleVariableHandleCommand |
| 10126790 | DataTypeCodeToString | 10126a00 | WriteNonDefaultTypedFieldText |
| 10127180 | ParseTextIntoTypedField | 101277c0 | PrintTypedFieldDescriptors |
| 10127c00 | RegisterMapNoAreasVariable | 10127c10 | WorldBspSubtreeIntersectsLeafMask |
| 10127cb0 | WorldBspSubtreeIntersectsLeafMaskDuplicate | 10127d50 | WorldInitializeInlineModels |
| 10127f20 | WorldBuildAreaConnectivityMask | 10127fe0 | WorldFloodConnectedArea |
| 10128080 | WorldChangeAreaConnectionState | 10128200 | WorldResetAreaConnections |
| 101282d0 | WorldAreAreasConnected | 10128360 | WorldGetLeafCluster |
| 101283b0 | WorldGetLeafArea | 10128400 | WorldInitializeBoxHull |
| 101285c0 | WorldSetBoxHullBounds | 10128660 | WorldFindPointLeafFromNode |
| 101286e0 | WorldFindPointLeaf | 10128710 | WorldCollectBoxLeavesRecursive |
| 101287e0 | WorldCollectBoxLeavesFromNode | 10128830 | WorldCollectBoxLeaves |
| 1001ebe0 | ClientParseSoundControlMessage | 100483b0 | SoundDispatchControlEvent |
| 10054720 | ServerCollectVisibleSnapshotObjects | 1012c3a0 | MciPausePlayback |
| 1012c400 | MciResumePlayback | 10038e20 | UiShowMissionResult |

New partial structures: `ShineCommandArgumentsPartial` (0x150 bytes, including
80 argument pointers), `ShineTypedFieldDescriptorPartial` (0x14-byte stride,
including an unknown word), and `ShineScoreboardEntryPartial` (0x11c bytes).
The scoreboard lookup return type uses the latter; opcode 8 writes its name,
while opcodes 9, 10 and 15 populate numeric fields of unresolved semantics.
These are in-memory layouts, not wire formats.

Server opcode 0x0c reads flags and optional signed16/byte values before a
sound-backend dispatch. The dispatch receiver is the same sound object used
by the opcode 0x0d named-sound playback path; the control action is unknown.
The [area connectivity code](../decomp/src/ShineEng/world_collision.cpp)
at `0x10128080` keeps symmetric portal reference counts. A successful
change starts a new flood pass, following links with positive counts.
`0x10127f20` sets one bit per area sharing the requested flood number,
or fills the mask with ones for area `-1` or `map_noareas`.

The snapshot collector checks area connectivity
and BSP visibility and caps its observed candidate list at 1024; its stack and
parameter reconstruction remain unreliable. The qsort comparator at `10055190`
is not defined as a Ghidra function and needs boundary review before recovery.

Static observations requiring reachability and runtime validation:
`ParseNextTextToken` has no visible token-length check;
`SizeBufferAppendCString` reads `data[used-1]` without a visible empty check;
some `ParseTextIntoTypedField` list cases lack a visible descriptor-count
check; `WorldAreAreasConnected` checks `count < index` rather than
`count <= index`. `FileOpenReadIntoOutput` returns 1 for a non-null output
pointer even when `fopen` fails. These observations do not establish exploits.

### Fragment staging and receive validation

`ServerSendClientMessages` (`100554e0`) emits staged data for an active
non-spawned client in 224-byte chunks using server opcode `0x18`, followed by
opcode `0x19` for the final fragment. Each chunk has a 16-bit length. The
client appends both kinds to the socket's buffer at `+0x1a178`; on `0x19`,
it appends the assembled data to the incoming message and resets staging.
That buffer and its backing storage at `+0x1a198` are now named
`fragment_staging_buffer` and `fragment_staging_storage` in
`ShineNetworkSocket`. The buffer's role depends on which side owns the socket.

Assembly at `1001f5cb..1001f5ef` and `1001f617..1001f63b` confirms that the
client reads the chunk length through `NetworkMessageReadSigned16`, then
passes the result directly to `SizeBufferWrite`, without a visible local
nonnegative-length or remaining-source check. The latter reserves using
signed size arithmetic and copies using an unsigned count. This is a
potential malformed-message memory-safety issue, not a demonstrated exploit:
upstream packet acceptance, runtime reachability, and consequences need
controlled verification.

#### Client receive path and obfuscation fields

The static network path to that parser is `ClientRunFrameAndPollServer`
(`1001a8a0`) → `ClientPollAndParseServerMessages` (`1001adf0`) →
`ClientReceiveNetworkOrDemoMessage` (`1001b090`) →
`NetworkReceiveSocketMessage` (`10003a30`) → transport vtable slot `+0x18`,
whose datagram implementation is `DatagramReceiveGameMessage` (`100044c0`).
That implementation receives a datagram, compares the source IP/family, then
validates its decoded sequence and 16-bit connection value with
`NetworkValidateGameMessageHeader` (`100040f0`). A successfully returned
message reaches `CClientParse_mfParseServerMessage` (`1001edd0`). This
establishes a static path, not that any particular malformed packet can pass
all checks in a live session. Demo playback reaches the parser via a separate
local-file branch.

The header sequence and 16-bit connection value are not cryptographic
authentication. Same-IP source-port changes are accepted by the datagram path
before header validation. The receiver checks the fragment read-overflow flag
at the top of its next opcode loop, but the fragment copy occurs first.

The server's `ServerApplyClientUserInfo` (`1004df80`) sets socket `+0x40e8`
when a nonempty `net_crypt` value is present and stores its parsed integer at
`+0x40ec`. `NetworkBuildAndSendGameMessage` (`10003ef0`) consults these fields,
along with another mode-dependent setting, before applying outgoing packet
obfuscation. They are named `obfuscation_configured` and
`obfuscation_peer_setting` in `ShineNetworkSocket`; negotiation semantics
and all possible writers remain unresolved.

[Game message framing](../decomp/src/ShineEng/game_messages.cpp) uses two
32-bit sequence words and a 16-bit connection value. The sender advances
its sequence before recording the last reliable send. The receiver accepts
only a newer sequence and the expected peer value, then records the skipped
packet count. A matching reliable acknowledgement releases the pending
buffer. Both loopback destinations use the same framing as the driver path.

Additional Ghidra names: `1001a4c0` → `ClientShouldSendMoveCommands` (demo,
socket-mode and rate gating) and `1012c150` → `MciPlayAudioTrack` (MCI track
validation and playback). The former's socket mode 1 meaning is not proven.

### Additional 50-function batch

These are descriptive names based on static behavior; the batch includes
shared command, sound, registry, collision and server-object helpers.

| Address | Name | Address | Name |
|---|---|---|---|
| 10052c90 | DynamicArrayFreeAndClear | 10123c80 | CommandBufferExecutePending |
| 1005c750 | ServerPrintObjectFieldDescriptors | 1012c010 | MciCloseDiscTray |
| 1012c050 | MciQueryDiscAndTrackCount | 1012c490 | MciCdConsoleCommand |
| 1012c880 | MciHandlePlaybackNotification | 1012c940 | MciUpdateVolumeAndPlayback |
| 1012ca00 | MixerSetCdVolume | 1012ca90 | MciInitializeCdAudio |
| 1012cc60 | MixerOpenDeviceReplacingHandle | 1012ccc0 | MixerFindCdAudioSourceLine |
| 1012cdc0 | MixerFindCdVolumeControl | 1012d000 | MixerGetCdVolume |
| 1012d080 | MciShutdownCdAudio | 1012dfb0 | WindowSetPositionWithHorizontalOffset |
| 1013f0a0 | ClientReconnectCommand | 1013f3d0 | ServerHandleChatCommand |
| 101409f0 | InputIsBoundCommand | 10140af0 | InputUnbindCommand |
| 10140d30 | ListMapsCommand | 10149470 | InterpolateWrappedAngle |
| 10149540 | NormalizeThreeAngles | 10149570 | ClassifyBoxAgainstPlane |
| 101497b0 | PlaneComputeNormalSignBits | 10149a20 | RegistryFindNameAndShortTag |
| 10149ab0 | RegistryInsertNameAndShortTag | 10149b80 | RegistryInitializeNameBuckets |
| 10149ba0 | RegistryConstructNamedTaggedEntry | 10149c30 | RegistryInitializeDualBuckets |
| 10149c60 | RegistryConstructDualIndex | 10149d10 | RegistryCreateByName |
| 10149db0 | RegistryCreateByNumericPair | 10149e10 | RegistryInsertDualIndexedFactory |
| 10149f30 | RegistryCreateByNameAndNumericPair | 10149fc0 | RegistryFindNameString |
| 1005cc00 | InputClearKeyBindingChain | 10149030 | VectorToPitchYawAngles |
| 10149220 | VectorSubtractScaledProjection | 101492b0 | VectorConstructPerpendicular |
| 10149380 | MatrixMultiply3x3 | 100569d0 | ServerCreateAndLinkObjectByClassName |
| 10056b50 | ServerCreateAndLinkObjectByType | 10056c90 | ServerCreateAndLinkObjectByNameAndType |
| 1014a030 | RegistryConstructDualIndexedFactory | 1004d4f0 | EntityRunRotatingMovement |
| 1004d5e0 | ServerProcessRecentPlayerEvents | 1005a6e0 | ServerTraceSphereStartSolidWorldObject |
| 1005a740 | ServerTracePointObjectsReturnHit | 1014ae80 | LightStyleResolveSavedReferences |

Created `ShineCollisionPlanePartial` (0x14 bytes): normal, distance, axis
type and normal-sign bits are observed; the last two bytes are unidentified.
The `CommandBufferExecutePending` line copy has no visible local bound for
its 1024-byte stack destination; upstream limits and runtime impact remain
unverified. `VectorSubtractScaledProjection` applies its reciprocal squared
length twice in the current decompilation; do not assume conventional
projection behavior for non-unit normals without further validation.

### Server movement receiver

The ten [movement](../decomp/src/ShineEng/server_client_move.cpp) and
[message processing](../decomp/src/ShineEng/server_messages.cpp) methods
at `1004d580` through `1004e700` use `__thiscall`. Call sites at `10054517`,
`100f6816` and `10117dbf` load `103379f4` into ECX. The recovered name
`ClientMovementProcessor` describes that receiver. Its storage extent is
unknown because these methods do not access its fields. In particular,
`ServerProcessRecentPlayerEvents` takes the first event index as its second
explicit argument. The separate movement scratch state at `10348ce0`
holds the registration flag and current movement pointer.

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
| `10003590` | Starts a master-list query when LAN is available and the local server is inactive. Clears 1024 records of 240 bytes, allocating them on first use without checking for failure. Schedules `10003690` after 0.1 seconds. |

The [scheduler](../decomp/src/ShineEng/network_schedule.cpp) at `10002d20`
removes each due callback before invoking it, then reads its next link again.
It stops at a future deadline or a self-link. An active master-list query
also gets a poll after this loop when the local server is inactive. The
request callback (`10003690`) schedules another attempt after half a second
if the query and request flags remain set at entry and the driver reports
success. The five static callback records start at `10168720`.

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

The [Winsock driver](../decomp/src/ShineEng/winsock.cpp) includes socket
setup, polling, address conversion, resolution and master status messages.
`OpenClientPort` calls the [network subsystem](../decomp/src/ShineEng/network_schedule.cpp)
at `100041e0` for its starting port. The driver tries up to 256 consecutive
ports, so a busy port 29200 can change the observed source port.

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

[`serlist`](../decomp/src/ShineEng/network_schedule.cpp) (`10002e60`)
schedules a send after 0.5 seconds and a poll after 0.7 seconds. The send
callback only reschedules if elapsed time is still below 0.5 seconds.
The poll repeats at 0.1-second intervals while elapsed time is below 1.5
seconds. Both skip driver zero when local search is disabled. The queue
insertion at `10002db0` writes the due time before scanning for the same
record and places a new item before equal deadlines.

In [LAN discovery](../decomp/src/ShineEng/datagram.cpp) (`10004f70`), a
nonzero argument broadcasts `-1` (32 bits), byte `2`, string `SHINE` and
byte `3`. Both calls drain replies. `100049a0` answers with `-1`, `0x83`,
three strings (address, hostname, map), then five bytes (current and maximum
players, version, game type, tactical). The client deduplicates by advertised
address, limits the list to eight entries and prefixes incompatible names
with `*`, keeping at most 14 characters of the original name.

The same listener echoes `0x60` as `0x61`. For a version-3 connect request
from an existing endpoint on the same transport, it resends acceptance
from the game socket if the connection is less than two seconds old.
At two seconds or later it closes the record and returns. These branches
were checked statically; packet delivery and retry timing remain untested.

### Server message polling (static analysis)

[ServerPollClientMessages](../decomp/src/ShineEng/server_messages.cpp)
(`1004e5d0`) selects each occupied slot and its player entity. It clears
the command of an inactive client after a successful read. A failed read
calls the drop routine with `Dropped due to read fail`. This also happens
after a disconnect command has already called the drop routine itself.

`1004e230` initializes a zero last-message timestamp to network time.
A receive result of zero checks `sv_timeout` for active clients and
`sv_loadtimeout` for loading clients. The comparison is strictly greater
than the limit. Within a message, the signed opcode −1 resumes polling;
opcode 7 discards one word before reading the last server message and
server command sequence as two more 32-bit words.

### Server precache and reliable updates (static analysis)

The [server precache routines](../decomp/src/ShineEng/server_precache.cpp)
look up names case-insensitively. Model registration (`10057150`) keeps
both the loader index and its reverse mapping to a server slot. In state 2
the server queues a reliable multicast with opcode `0x1c` and the model
name. Sound registration (`10057290`) reports an error outside state 1,
but still has a state-2 path for opcode `0x1d` if execution continues.
Sound and effector lookup return zero during client prediction. Outside
prediction a missing effector (`10057460`) raises an error, while a missing
sound triggers registration and another lookup.

### Demo records and server snapshots

The [server snapshot writer](../decomp/src/ShineEng/server_snapshot.cpp)
(`0x10054c30`) sorts up to 1,024 entities and copies them into a 2,048-entry
ring. It keeps 32 frames per client. A delta request 29 or more frames old,
or one whose first entity is at least 2,048 records behind the next write,
falls back to a full snapshot. Message 26 carries the frame sequence, server
time, delta distance, flags, player and entity deltas, then the area mask.

The collector (`0x10054720`) marks each object with the snapshot number
before following portal views. It saves and restores the current leaf and
both BSP scratch masks across recursion. Objects with server flag `0x40`
use the hearability mask; ordinary visible objects use the visibility mask.

The [client snapshot code](../decomp/src/ShineEng/client_snapshot.cpp) uses
two 64-entry rings. `ClientBuildAndSendMoveCommands` (`0x1001a550`) looks up
the command number sent `1 + cl_PacketDup` packets ago, clamping duplication
to 0–5. It delta-encodes subsequent commands starting from a zero command.
Prediction and the HUD read the same command history through
`ClientInputGetUserCommand` (`0x1001d310`). The snapshot event names at
`0x1016a000` cover IDs 32–88. The next bytes spell `LastEvent`, so ID 89
has no string pointer. The [event dispatcher](../decomp/src/ShineEng/client_event_playback.cpp)
(`0x10008e40`) still accepts 89 for the debug name lookup. For ordinary
objects, `0x10008dd0` compares the full event word with the previous one
before clearing bits `0x300` for dispatch. A change to those bits can
therefore replay the same event. Objects with a kind above 32 dispatch
once until their stored event returns to 32 or below.

`ClientAdjustServerTimeDelta` (`0x1001a410`) skips adjustment during demo
playback. Errors over 500 ms reset the client clock; errors over 100 ms
halve the difference. For smaller errors the offset falls by 2 ms after
extrapolation and rises by 1 ms otherwise.

The [client demo path](../decomp/src/ShineEng/client_commands.cpp) writes
a little-endian 32-bit length followed by the receive buffer, then flushes
each record (`1001b020`). Playback (`1001b090`) checks the 8192-byte limit
before testing whether the header read succeeded. A zero length returns
without reading a payload. A short payload stops playback.

On the [server](../decomp/src/ShineEng/server_lifecycle.cpp), `10054620`
averages `ackTime - sentTime` across the 32 frame slots with positive
acknowledgment times, then clamps the result to 0–0.999 seconds. An active
client without samples gets zero; an inactive client gets 0.999.
`ServerWriteSnapshotObjectDeltas` (`10054af0`) merges two sorted sequences
in the 2048-entry circular buffer. Equal entity numbers use the previous
state, additions use the indexed baseline, and removals pass a null new
state. A ten-bit zero terminates the list.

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

When `g_nLan_socket_active` (`0x103b1a60`) `== 0`, `10003920` calls `100037c0`, which reads a
local staging buffer: it accepts a 32-bit `-1`, byte `1`, NUL-terminated
`SHINE`, byte `3`, then a signed 16-bit value. On successful allocation it
sets socket fields `+0x2a198` to `0x302` and `+0x2a19a` to that value,
and stages a response consisting of `-1`, byte `0x81`, and 16-bit `0x302`
through `10003730`. This is a local-buffer branch; it is **not** by itself
proof that the same bytes occur on the wire. The serializer's bit alignment
and byte order, malformed inputs and other handshake paths remain open.

| Address | Ghidra function | Evidence / qualification |
|---|---|---|
| `10001070` | `NetworkMessageWriteBits` | Writes low bits LSB-first. Requires four free bytes before validating the width. Outside width 32, the positive-width warning uses `value > (1 << width)` or a negative value. The negative-width check shifts by `width - 1` before negating the width; x86 masks the shift count. |
| `10001170` | `NetworkMessageWriteByte` | Named wrapper, underlying behavior requires detailed review. |
| `10001190` | `NetworkMessageWrite16Bits` | Named wrapper, requires detailed review. |
| `100011b0`, `100011d0` | `NetworkMessageWrite32Bits_*` | Two named wrappers, distinction requires review. |
| `100011f0` | `NetworkMessageWriteString` | Writes NUL-terminated text, fatal check for length above `0x7ff`; a nonzero bit offset causes an additional `used` increment before writing. |
| `10001340` | `NetworkMessageReadBits` | LSB-first, no internal bounds check. Negative widths request signed mode. If the high bit is set, the routine ORs in logical `!((1 << width) - 1)` after taking the absolute width. This leaves widths 1–31 unsigned and sets bit 0 for width 32. See [the VC6 reconstruction](../decomp/src/ShineEng/net_msg.cpp); this is static evidence. |
| `10001410`, `10001440`, `10001470` | `NetworkMessageReadSignedByte`, `ReadUnsignedByte`, `ReadSigned16` | Wrappers; byte reader has a bounds check, but do not assume all wrappers do. |
| `100014a0`, `100014d0` | `NetworkMessageRead32`, `ReadFloat32` | Named wrappers; floating-point representation and failure paths need review. |
| `10001510` | `NetworkMessageReadString` | Returns a shared static buffer, overwritten by subsequent calls; alignment adjustment and direct unchecked bit reads are important. |
| `10001570` | `NetworkMessageReadFixed24` | Existing Ghidra analysis: signed 16-bit component plus unsigned byte / 256, returned via x87; component failure paths are independent. |
| `10001600` | `NetworkMessageParseDeltaObject` | Reads a 176-byte entity state relative to the baseline. |
| `10001990` | `NetworkMessageWriteDeltaObject` | Table-driven delta writer; see below. |
| `10001cc0`, `100020d0` | `NetworkWritePlayerStateDelta`, `NetworkReadPlayerStateDelta` | 52 field descriptors followed by four change masks for 16-element arrays. |
| `10002510`, `100026d0` | `NetworkWriteCompactRecordDelta`, `NetworkReadCompactRecordDelta` | Command deltas, with a choice of two time representations on read. |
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
44 dwords for removals. The writer accepts object number 1024 and reports
the baseline number on error. The parser rejects 1024. The compact integer
path for floats covers exact integers from −4095 through 4095.

The [VC6 reconstruction](../decomp/src/ShineEng/size_buffer.cpp) includes
the entity descriptors, 31 change-mask presets at `10168b98`, and player
descriptors at `10168d10`. The latter address a 1660-byte baseline. With
no baseline, the player reader and writer use zeroed state. Changed powerup
times are compared as floats and sent as integers. See [SDM](file-formats/SDM.md)
for the wire layout. This comparison checks compiled code and initial data;
the live precache tables still depend on the session.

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
# Client snapshot follow-up

The server-browser UI selects between local discovery and master-list views.
`UIServerBrowserRefreshLocalList` (`0x1002d350`) starts discovery, runs
scheduled callbacks while the discovery flag remains set, and rebuilds rows;
`UIServerBrowserUpdateMasterRows` (`0x1002ff70`) incrementally displays master
entries. These are UI observations, not additional protocol or NAT evidence.

The HUD routine `ServerDrawClientMessageGraphs` (`0x100219d0`) samples
per-client diagnostic series labeled reliable/unreliable messages or object
messages when its display is enabled. This observation concerns graph display,
not packet format or network behavior; see `HUD-RE.md`.

The [server snapshot writer](../decomp/src/ShineEng/player_snapshot.cpp)
(`1011e900`) optionally rounds both position and view angles to whole units,
with ties away from zero. External events above 32 take precedence. Otherwise
it copies the latest of two event slots and puts the low two sequence bits
in bits 8–9 of the event ID.

[Client prediction](../decomp/src/ShineEng/client_models.cpp) (`10012ef0`)
replays up to 64 commands. It prefers the next snapshot when neither
snapshot marks a teleport and keeps the local smoothing history across the
copy. A demo, `cg_NoPredict` or movement flag `0x1000` selects interpolation
instead. This behavior was checked statically.

`ClientAdvanceSnapshotsForTime` (`0x1000e5c0`) reads available snapshots,
stages the next, and transitions until client time falls between their times.
`ClientInterpolateSnapshotObjectTransform` (`0x1000e9e0`) blends positions
and wrapped angles from the current and next snapshot trajectories. This
describes local snapshot processing, not evidence of live packet delivery.
# IPv4 address layout follow-up

The Ghidra `ShineIpv4Address` type (previously `ShineIpv4AddressPartial`)
describes the complete 16-byte Winsock-compatible IPv4 address: family at
+0, network-order port at +2, address bytes at +4, and eight bytes of
`sockaddr_in` trailing storage at +8. `WinsockGetLocalSocketAddress`
(`1012dd00`) zeroes 16 bytes and passes that size to `getsockname`;
`WinsockParseNumericIpv4Address` (`1012dc80`) writes family, port, and IPv4
address, and `WinsockCompareIpv4Address` (`1012df30`) compares those fields.
The trailing bytes are not guaranteed initialized by every constructor.
# Move-command layout follow-up

`ShineMoveCommand` (previously `ServerMoveCommandPartial`) is 16 bytes; +4 through +9
are now three separately modeled 16-bit values. `NetworkWriteCompactRecordDelta`
(`10002510`) and `NetworkReadCompactRecordDelta` (`100026d0`) independently
encode/decode each word. The same
functions encode bytes +0x0a through +0x0c and the 16-bit value at +0x0e,
but do not access +0x0d. `ServerReadDeltaMoveCommands` (`1004de00`) zeroes
the baseline and decodes subsequent 16-byte records in stack storage before
copying four words to client state. The skipped byte in those destinations is
not initialized by the decoder itself; whether this matters is unverified.

The [server command reader](../decomp/src/ShineEng/server_client_move.cpp)
asserts a count of 1–63 and decodes each command against its predecessor.
It timestamps the acknowledged frame in slot `lastServerMessage & 31`
even for inactive clients. Inactive clients then lose their delta baseline
and return. Active clients skip commands with timestamps later than the
last command in the batch; each accepted command goes through `1004d940`,
which also handles bot movement.

Further tracing identifies +4/+6/+8 as encoded view-angle components:
`ClientInputBuildUserCommand` (`1001c340`) converts three client view angles
into 16-bit values, and `FUN_10122530` adds per-axis offsets and converts them
back for movement. +0x0a, +0x0b and +0x0c are signed forward, lateral and
vertical movement inputs respectively, based on their vector arithmetic in
`FUN_10120cc0` (`10120cc0`). The client builder zeroes all 16 bytes first.
The codec skips +0x0d, and zeroing the client's copy does not prove the
received copy is initialized. The original component names and button-bit
meanings also need verification.

Follow-up: `RunShineEngine` (`1013df70`) constructs the global application;
`FUN_1013c030` constructs its +0x0c joystick object with `FUN_10131f20`.
That constructor installs vtable `1015bf04`, whose +0x0c slot points to
`10132640`. This is the indirect callback invoked by
`ClientInputGenerateAndSendCommands` (`1001c630`). Raw disassembly from
`10132640` through its returns at `10132a73` shows accesses to command angles
and forward/side bytes but none to +0x0d. This callback is not currently a
Ghidra function; no function was created. Together with the 16-bit buttons'
alignment, builder zeroing, and codec omission, this supports treating +0x0d
as an alignment byte in the complete observed 16-byte layout. Its original
declaration and any unexamined external uses are not proven. The server
decoder does not initialize this byte, so whole-record copies must not be
assumed to contain a deterministic value there.
