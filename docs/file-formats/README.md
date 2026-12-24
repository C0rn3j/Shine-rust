# Shine file formats

Paths below are relative to `Data/`. Match names case-insensitively, including
extensions. These notes describe the local HTT extract and the Rust readers.
Counts are observations from that extract; reader limits may differ from the
original engine's. Preserve unknown fields when editing.

| Extension | Contents | Example |
|---|---|---|
| [SLV](SLV.md) | Compiled level, entities, collision and lighting | `Maps/enter.SLV` |
| [SES](SES.md) | Effector definitions for materials and UI | `Effectors/RudyBear/Menus.ses` |
| [STX](STX.md) | Texture archive, palettes and conversion tools | `Textures/T00.stx` |
| [OFS](OFS.md) | Bitmap font metrics | `System/font_large.ofs` |
| [SMD](SMD.md) | Model mesh and skeleton | `models/monk_2.smd` |
| [SMA](SMA.md) | Binary animation tracks | `models/pistol/pistol.sma` |
| [SMS](SMS.md) | Text animation tracks and bone aliases | `models/Cartridge.sms` |
| [SDM](SDM.md) | Recorded client messages | `Demos/enter-sp-2bots.sdm` |
| [SCR](SCR.md) | Rules, profiles and campaign tasks | `Scripts/SingleRules.scr` |
| [MAP](MAP.md) | Bot navigation and AI definitions | `BotMaps/enter_rmp.map`, `Scripts/mario.map` |
| [TXT](TXT.md) | Model descriptors and map rotation | `models/Cartridge.txt`, `Maps/maps.txt` |
| [INI](INI.md) | Bot message lists | `Scripts/Mario.ini` |

## SPCK v1

SLV, SMD, SMA and STX share this container. Identify the contents by entry
names. All binary layouts in this directory use little-endian numbers;
offsets and sizes are in bytes. Record offsets refer to decoded entries.

The [STX header and directory tables](STX.md#11-archive-header-20-bytes-little-endian)
apply to all four formats. Ignore the texture-specific metadata values for
other archives. Start at the absolute offset in header word `+16`, follow
each 88-byte record's `next` at `+72` for the count at `+12`, then expect a
negative link. Reject cycles and out-of-file ranges. The first ASCII
case-insensitive name match wins; bytes following the first NUL in the name
field can contain garbage.

### Decoding an entry

Read `stored_size` bytes at `file_offset`. Compression `0` stores the payload
verbatim. For `2`, the first four bytes give the decoded `u32` length. Bound
that length before allocating. Decode the rest as follows:

1. Use a 4096-byte ring. Fill positions `0..0xfed` inclusive with spaces
   (`0x20`); start writing at `0xfee`. The Rust decoder rejects references
   to the last 18 positions until written.
2. Read a flag byte, then up to eight tokens, low bit first. A set bit
   copies one literal. A clear bit reads two bytes `lo, hi` and copies
   `(hi & 15) + 3` bytes starting at ring index `lo | ((hi & 0xf0) << 4)`.
3. Emit each byte to both output and ring immediately, advancing indices
   modulo 4096. Copies can overlap. Repeat until the stored input ends;
   verify the exact decoded length.

See [`ResourceArchive` and `decode_lzss`](../../src/renderer/formats/resource.rs).
