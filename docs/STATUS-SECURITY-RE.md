# Status, kick, and received datagram investigation

Static inspection of `Bin/ShineEng.dll` SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
No live server/client experiment was performed for this investigation.

## Status command

The registered `status` handler starts at `1013e300` (not currently defined
as a Ghidra function). It selects a console output helper at `1013e2c0` for
local output or a client-message output helper at `10053750` for remote
output. Both helpers expect the first stack argument to be a printf format.

* At `1013e390` the handler pushes the address `10140cb0` as the first `%i`
  argument of `"players: %i active (%i max)\n\n"`. It pushes the maximum
  player count from `102a7b90` as the second argument. `10140cb0` contains
  `mov eax,[ecx]; ret`, not the player count. This is a definite bad argument;
  the relationship to the user's observed underflow is not established.
* `1019c6d8` is a candidate active-connection count: the server accept path
  `10054140` increments it, `10054230` decrements it when removing a client,
  and master status sends it. Its initialization and every lifecycle edge
  have not been verified.
* The active-player output calls at `1013e432` and `1013e447` push `0, 5`
  before the format pointer. Those are not parameters of either selected
  helper; they make its format argument null. This is a plausible cause of a
  status crash when a player slot is active, but was not reproduced here.
  Their shared caller cleanup assumes those extra arguments are present.
* The local helper `1013e2c0` also forwards its formatted result as the
  system print format; a literal-percent-safe path needs separate review.

## Kick command

`RegisterGameCommands` registers the `kick` handler at `10140390`. For a
non-local command, the code at `101403b5` checks the current player record's
`+0x0c` field only when global `1029f948` is nonzero; if the global is zero,
that check is bypassed. The global's initial image bytes are zero, and this
Ghidra program reports two direct read references and no direct write
references. That does **not** prove the runtime value stays zero: indirect
writes and other initialization are not ruled out. The exact field meaning,
policy, and whether an ordinary remote player can kick anyone in practice
remain untested. Do not equate the local-host path with remote authorization.

## Per-client UDP datagrams

`DatagramReceiveGameMessage` at `100044c0` receives a datagram and compares
its source against the socket's saved address. The Winsock address comparator
at `1012df30` returns -1 for a family/IP mismatch, 0 for an exact match and 1
for an IP match with a different port. The receive path accepts either 0 or 1
and updates the saved port **before** calling
`NetworkValidateGameMessageHeader` (`100040f0`). The latter transforms the
buffer and checks sequence and a 16-bit value. `NetworkMessageRead32` checks
the buffer's used length, but the preceding transformation and all short-packet
handling have not been established safe.

This identifies behavior worth testing, not proof of the reported match
interruption or its cause. Reproduce in a disposable local-only server/client
setup, recording source and destination addresses, received bytes, connection
state before and after each packet, and whether legitimate traffic continues.
Avoid drawing conclusions from packet rejection alone.

### Follow-up: foreign-source disconnect

The address mismatch path at `1000454a` returns -1, the same result as a
socket error. `NetworkReceiveSocketMessage` propagates it to
`ServerReadClientMessages` (`1004e230`), which returns failure; its caller
`ServerPollClientMessages` (`1004e5d0`) then removes the affected player for
read failure. This is a static call-path conclusion, not an observed server
crash or proof the entire match ends. It does not depend on payload contents.

The launcher now changes only this mismatch result to 0 (no message), leaving
the actual socket error path unchanged. `SHINE_FIX_DATAGRAM_SOURCE=0` disables
the default-on guard. The selected DLL is not changed on disk.
`scripts/test-datagram-source.py` invokes the real DLL receive handler with a
synthetic driver and actual DLL address comparator: the different-IP packet
returns -1 before the patch and 0 after it, while no-data returns 0. This test
does not simulate a joined player or a live socket, check other receive errors,
or exercise valid traffic.

The same-IP port update still precedes header validation. The decoder reads
the first dword before checking the buffer's used length, and header validation
does not explicitly reject its read-overflow flag. Their practical impact and
safe compatibility-preserving fixes remain unverified. In particular, this
guard does not fix those issues or authenticate peers; legitimate port
migration and continued traffic must be tested before changing that logic.

## Next steps

The launcher now guards the identified status defects. `scripts/test-status-fix.py`
exercises the original DLL handler with synthetic zero/one-player state through
both local output and the real remote message writer. It is not an interactive
multiplayer test; the connection counter's full lifecycle remains unverified.
Separately test kick authorization with two controlled clients and inspect the
gate's initialization. Validate datagram rejection and legitimate port
migration before changing transport behavior. The kick report and the
remaining datagram behaviors are unaddressed.
