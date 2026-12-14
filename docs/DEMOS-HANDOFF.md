# Original demo playback handoff

## Status

**Playback is not implemented.** The native game does not yet decode the
original client protocol or drive its renderer from network snapshots. The SDM
framing reader in `src/engine/demo.rs` is a first step, not a player.

Inspect an SDM without starting SDL or the game:

```sh
cargo run --release --bin ShineNative -- --inspect-demo demos/enter-sp-2bots.sdm
```

The inspector reads a file incrementally, preserves empty records, rejects
truncation and message lengths above 8192, and reports counts. It does
not verify message contents, reconstruct timing, or render anything. The
supplied file ends with a one-byte record, so short records must be preserved
despite the original reader's ten-byte network-header reads.

## Evidence

Static inspection used the existing Ghidra `/ShineEng.dll` project program,
whose recorded executable path and SHA-256 match the selected `Bin/ShineEng.dll`
baseline `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
These are static observations, not a runtime recording or proof of behavior for
other versions:

* `ClientPlayDemoCommand` (`1001b790`) opens the SDM and reads one four-byte
  initial word before allocating a network connection. Its meaning is unknown.
* `ClientReceiveNetworkOrDemoMessage` (`1001b090`) reads a four-byte length,
  returns without processing a zero length, and otherwise reads that many bytes.
  It rejects lengths whose signed interpretation exceeds `0x2000`; the native
  reader deliberately also rejects negative lengths and truncated data.
  The original then consumes two 32-bit values and a 16-bit value from the
  message buffer before handing the remainder to its ordinary client parser.
* `ClientWriteDemoMessage` (`1001b020`) writes a length and message bytes.
  The byte-order conversion is indirect in the DLL; little-endian lengths are
  directly corroborated by the supplied file, not yet by cross-version tests.
* `src/engine/runtime.rs` models some original client timing, including a
  `demo_frame * 0.05 + demo_base_time` timedemo path; this alone does not
  establish the normal playback schedule.

For `demos/enter-sp-2bots.sdm`, the first word is `0xffffffff`; framing consumes
the entire 2,412,970-byte file as 27,609 nonempty messages and 27,569 empty
records, with maximum message length 634 and a final one-byte message `02`.
These are file observations, not a
validated gameplay replay. Do not treat empty records as EOF or silently discard
them when investigating timing.

## Next steps

1. Trace the caller of `ClientReceiveNetworkOrDemoMessage`, its message opcode
   dispatcher, sign-on/configuration strings, snapshot/delta decoding, and demo
   pacing. Record verified names and types in the existing Ghidra project.
2. Port the protocol reader with bounded reads, entity baselines, delta history,
   server time and malformed-input tests. Capture expected decoded states from
   the original in a disposable staged installation; compare multiple demos,
   not only this file.
3. Build a native playback session that loads the recorded map and assets and
   feeds reconstructed player camera, entity poses, events and audio into the
   existing frontend without running local AI or accepting gameplay input.
   Handle EOF, errors, stop, and return to menu; verify playback rate and visual
   output against the original. Integrate `.sdm` discovery and selection in
   the demos menu (currently it scans `.dem`), only when playback is real.
4. Add end-to-end staged launch tests and document controls and unsupported
   protocol/version variants. Do not claim compatibility based on framing alone.
