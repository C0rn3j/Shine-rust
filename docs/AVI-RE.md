# AVI playback investigation

Static addresses refer to selected 32-bit `Bin/ShineEng.dll`, SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
Ghidra is the canonical source for names, inferred types, and comments.
This investigation covers the AVI player and its direct game/renderer/audio
boundaries, not every implementation behind the renderer or Windows APIs.

## Recording and playback reconstruction

The [VC6 implementation](../decomp/src/ShineEng/video_avi.cpp) covers the
recorder, player and `CommandPlayAvi`. Its [declarations](../decomp/src/ShineEng/video_avi.h)
describe a 208-byte recorder and a 440-byte player. The object-code comparison
checks the calls into Video for Windows and waveOut. Codec availability,
device timing and playback behavior still depend on the runtime.

`AviRecorderInitializeLibrary` (`0x10018d40`) requires a Video for Windows
version of at least `0x010a` in the high word. The recorder opens a video
stream with scale 1 and the caller's frame rate, asks `AVISaveOptions` for
compression settings, and supplies the bitmap header and palette to the
compressed stream. `AviRecorderWriteVideoFrame` (`0x10018e80`) writes one
keyframe at sample `2 * frameCount` and increments the count only on success.

## Ghidra coverage index

The following player routines now have descriptive names and entry comments in
the selected `ShineEng.dll` Ghidra program. These are behavioral summaries,
not claims that every error path or indirect dependency has been validated.

| Address | Ghidra function | Role |
|---|---|---|
| 10018f30 | AviPlayerConstruct | Initialize selected fields and VfW |
| 10018f70 | AviPlayerDestruct | Close streams/file and VfW |
| 10018f90 | AviPlayerOpenFile | Open AVI file |
| 10018fe0 | AviPlayerCloseFile | Release file |
| 10019000 | AviPlayerOpenStreams | Acquire video/audio streams |
| 100190d0 | AviPlayerCloseStreams | Stop and release streams |
| 10019120 | AviPlayerStart | Start timer/video/audio |
| 100191d0 | AviPlayerStop | Stop and reset playback |
| 10019200 | CAviPlay_mfMovieUpdate | Decode, upload, draw |
| 10019410 | AviPlayerInvalidateVideoClock | Invalidate clock |
| 10019420 | AviPlayerPrepareVideo | Decoder, texture and DIB setup |
| 100195d0 | AviPlayerStartVideoClock | Set clock and end time |
| 10019630 | AviPlayerCloseDecoderAndTexture | Close decoder and texture |
| 10019670 | AviPlayerPrepareAudio | Configure waveOut and buffers |
| 10019910 | AviPlayerCloseAudio | Release audio buffers/device |
| 10019980 | AviPlayerStartAudio | Prime and start audio |
| 10019a50 | AviPlayerStopAudio | Reset/close audio |
| 10019ab0 | AviPlayerResumeAudio | Restart waveOut |
| 10019ad0 | AviPlayerReadAudioBlocks | Read AVI audio into ring |
| 10019b70 | AviPlayerQueueAudioBlocks | Submit ring to waveOut |
| 10019be0 | AviPlayerOnAudioComplete | Refill on completion |
| 10019c20 | AviPlayerDispatchAudioComplete | Global player dispatcher |
| 10019c30 | CommandPlayAvi | Command, render loop, teardown |

`g_active_avi_player` is typed as `ShineAviPlayer *`; the player type is also
applied to the constructor, video setup, update and decoder-close receiver.
Field comments record evidence and uncertainties. The shared sound setup and
shutdown routines `10047200` and `100475d0` have boundary comments; their
full implementations, the renderer's indirect virtual targets in
`RendOGL.dll`, Windows/VfW internals, and compiler exception helpers have not
been comprehensively reversed. Unknown object gaps remain undefined on purpose.

## Reproduced end-of-stream hazard

The reported game fault was at `10019286`, `mov ecx,[eax+8]`, inside
`CAviPlay_mfMovieUpdate`. EAX is the unchecked result of
`AVIStreamGetFrame`; this instruction is reached only in the GDI stretching
branch. A null result would access address 8. The original fault's registers,
sample index and time were not captured, so the actual fault cause is not
proved.

`AviPlayerStartVideoClock` (`100195d0`) stores
`AVIStreamSampleToTime(video, AVIStreamStart(video)+AVIStreamLength(video))`
as the end time. `CAviPlay_mfMovieUpdate` computes wrapping 32-bit
`timeGetTime()-start_ticks`, does a **signed** comparison, and exits only
when elapsed is strictly greater than end time. Otherwise it converts elapsed
directly with `AVIStreamTimeToSample` and calls `AVIStreamGetFrame`. At
exactly the end time this can select the first sample outside the stream.

An independent 32-bit program `scripts/avi-vfw-probe.c`, compiled with
`i686-w64-mingw32-gcc -O2 scripts/avi-vfw-probe.c -lavifil32 -o /tmp/opencode/avi-vfw-probe.exe`
and run under local Wine against `NMG/HTT/Data/Video/intronmg.avi`, produced:

| Time ms | VfW sample | Frame |
|---:|---:|---|
| 24960 | 624 | valid |
| 24999 | 624 | valid |
| 25000 | 625 | valid |
| 25039 | 625 | valid |
| 25040 | 626 | null |
| 25041 | 626 | null |

Stream start was 0, length 626, calculated end 25040 ms. Valid frames reported
512x384, 24 bits, BITMAPINFOHEADER size 40. This demonstrates a real
end-boundary failure mechanism in this Wine/VfW setup, not execution of the
engine, nor proof that the user's runtime file or environment matches it.
If the engine takes the stretching path and renders at the exact millisecond,
the observed null result would cause the recorded instruction to fault.
Other decoder failures can produce null earlier; in the direct-upload branch a
null pointer is instead added to the stored format size and passed to the renderer.

The local AVI SHA-256 is
`45af4f0bcb8b500f53c52a029a392d75b48d1283cfa291f03ff308da1c6618e5`.
`ffprobe` identifies Cinepak (`cvid`) 512x384 at 25 fps, 626 frames, plus
44.1 kHz mono 16-bit PCM audio. FFmpeg decoded it to null without reporting
errors. Neither result identifies the file used in the original crash.

## Call path and lifecycle

* Startup queues `aviplay intronmg.avi full` (`101978ac`); `RegisterGameCommands`
  registers the command callback `CommandPlayAvi` (`10019c30`).
* The callback resolves the path, allocates a 0x1b8-byte player, calls
  `AviPlayerConstruct` (`10018f30`, `AVIFileInit`), `AviPlayerOpenFile`
  (`10018f90`, `AVIFileOpenA` with flag 0x20), and `AviPlayerOpenStreams`
  (`10019000`, first `vids` and optional first `auds` stream).
* `AviPlayerPrepareVideo` (`10019420`) reads AVI stream info and format,
  opens a VfW frame decoder, checks decoding sample zero, and requests a
  renderer texture via vtable slot `+0xdc`. It returns -20 if no video stream,
  -21 on subsequent preparation failure, 0 on success.
* `AviPlayerStart` (`10019120`) requests timer resolution, starts audio when
  present, and initializes the video clock. The `full` argument sets
  player `+0x80`. The synchronous command loop renders with flag 0x10,
  checks Escape, and dispatches window audio completion messages.
* `RenderGameFrame` (`100460a0`) invokes update when the AVI flag and global
  player are set. A zero result calls `UpdateUiStateAfterMovie` (`10046040`).
  **Correction:** that helper changes UI/menu state; it is not the destructor.
  Once the loop ends, `AviPlayerDestruct` (`10018f70`) calls stream close,
  file release, and `AVIFileExit`; the command frees the object.
* `AviPlayerCloseStreams` (`100190d0`) stops playback, closes decoder and
  renderer texture (`10019630`, vtable `+0xe0`), closes audio, and releases
  AVI streams. Resource handling on partial initialization and GDI object/DC
  cleanup needs closer investigation; do not assume conventional ownership.

## Frame path and inferred structure

Ghidra type `ShineAviPlayer` covers the 0x1b8-byte allocation with observed
offsets and gaps. Names for audio units are provisional. Key offsets:

| Offset | Meaning |
|---:|---|
| 00/04/08/0c | frame decoder, AVI file, video stream, audio stream |
| 14/18 | playing and paused state |
| 24/28/2c | multimedia timer period, start tick, end time |
| 3c/40/44 | source format bit depth, destination width, destination height |
| 48/4c | source stream format byte count, use GDI stretch flag |
| 50–60 | DIB bitmap, pixels, previous GDI object, screen and memory DC |
| 64/74/78 | starting, first, and last sample |
| 7c/80 | renderer texture handle and fullscreen flag |
| 84/88 | waveOut handle and audio start time |
| a0/a4/a8 | audio sample size, samples per block, next block |
| ac–1ab | 64 pointers to WAVEHDR allocations |
| 1ac/1b0/1b4 | read ring index, queued ring index, queued count |

Setup compares renderer-reported target width and height with the decoded
frame dimensions. In assembly `100194f3`–`10019503`, the *width* output is
stored to both destination width and height, even though the separate height
output is used for the comparison. The resulting square DIB may be intentional
texture behavior or a bug; the renderer contract is not established.

If dimensions differ, each update uses `StretchDIBits` into that DIB and
uploads its pixels using renderer vtable `+0xe4`; otherwise it uploads
directly from the decoded frame. Both paths use the **source stream format
size** saved at `+0x48` as the decoded frame pixel offset, rather than deriving
the offset from the returned bitmap header/palette. This is a compatibility
assumption and needs testing on paletted or differing-format streams.
Fullscreen draws with vtable slot `+0x80`; windowed uses `+0x70`.
These slot meanings and texture format/orientation need verification against
the selected `RendOGL.dll`.

## Audio boundaries

`AviPlayerPrepareAudio` (`10019670`) reads stream info and format, accepts
PCM format tag 1, opens waveOut with a window callback, and prepares 64
WAVEHDR-plus-data allocations. `AviPlayerStartAudio` (`10019980`) initializes
ring indices and starts playback. `AviPlayerReadAudioBlocks` (`10019ad0`)
reads from AVI into ring entries; `AviPlayerQueueAudioBlocks` (`10019b70`)
calls waveOutWrite. Completion dispatch (`10019c20` / `10019be0`) refills and
requeues; stop/reset (`10019a50`) and close (`10019910`) release audio.
Exact block units, callback ordering, error handling and synchronization are
not yet validated; early errors in the reader return before committing its
local block count to the object.

## Next validation and reimplementation requirements

1. Capture the user's actual file hash, EAX, elapsed, stored end time,
   sample, frame pointer and stretch flag at the crash, using a staged build or
   an interactive debugger. Compare exact API outcomes on that environment.
2. Test frame decode failures at start, middle and end, nonzero stream start,
   wraparound, timing jumps, and renderer output dimensions. A safe replacement
   must check null regardless of boundary; choosing stop, hold-last-frame or
   error is a deliberate behavior change to test.
3. Validate texture create/update/draw formats, stride, orientation, aspect
   ratio, DIB/GDI lifetime, and renderer behavior before replacing this path.
4. Test audio synchronization, message delivery, skip/escape, no-audio and
   non-PCM files, startup/cleanup failures, and repeat playback. Compare with
   original where it does not crash. A small opt-in Rust clock-invalidation
   helpers and a default-on null-frame guard are available. The guard keeps the
   original player and ends playback on null; it is not a full Rust port.
