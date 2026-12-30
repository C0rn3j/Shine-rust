"""Select i386 compiler helpers from the VC98 runtime archive."""

import hashlib
import struct
from dataclasses import dataclass

from verify_shineeng import read_coff


LIB_SHA256 = "3efc3ddf045a459a2b6403f0b821be2cb7c316ffca67dddddb346cea7a9e4f63"


@dataclass(frozen=True)
class Member:
    """Present an in-memory archive member to the shared COFF reader."""
    symbol: str
    data: bytes

    def read_bytes(self):
        return self.data

    def __str__(self):
        return f"msvcrt.lib({self.symbol})"


def member_at(archive, pos):
    header = archive[pos:pos + 60]
    if len(header) != 60 or header[-2:] != b"`\n":
        raise ValueError("Invalid archive member header")
    size = int(header[48:58])
    start = pos + 60
    if size < 0 or start + size > len(archive):
        raise ValueError("Invalid archive member length")
    return archive[start:start + size]


def members(archive, wanted):
    # The first linker member pairs big-endian file offsets with terminated
    # names. Consult the public symbols so paths in the long-name table and
    # multiple public aliases in chkstk.obj need no special handling.
    if not archive.startswith(b"!<arch>\n/ "):
        raise ValueError("Missing COFF archive index")
    index = member_at(archive, 8)
    count, = struct.unpack_from(">I", index)
    if count > (len(index) - 4) // 4:
        raise ValueError("Truncated COFF archive index")
    names = index[4 + 4 * count:].split(b"\0")
    if len(names) <= count:
        raise ValueError("Truncated COFF symbol names")
    found = {}
    for i, name in enumerate(names[:count]):
        symbol = name.decode("ascii")
        if symbol in wanted:
            if symbol in found:
                raise ValueError(f"Duplicate CRT symbol {symbol}")
            pos, = struct.unpack_from(">I", index, 4 + 4 * i)
            found[symbol] = Member(symbol, member_at(archive, pos))
    if found.keys() != set(wanted):
        raise ValueError("Missing CRT helper")
    return found


def link_helpers(image, known, library, wanted=("__chkstk", "__allmul")):
    archive = library.read_bytes()
    if hashlib.sha256(archive).hexdigest() != LIB_SHA256:
        raise ValueError(f"{library}: unexpected VC98 runtime archive")
    helpers = members(archive, wanted)
    for symbol, member in helpers.items():
        obj = read_coff(member)
        sections, symbols = obj
        (sec,) = [s for n, s, pos in symbols.values() if n == symbol and s > 0 and not pos]
        flags, = struct.unpack_from("<I", member.data, 20 + 40 * (sec - 1) + 36)
        address = known[symbol]
        if (flags & 0x00f00020) != 0x00500020 or address % 16 or sections[sec][1]:
            raise ValueError(f"{member}: expected 16-byte aligned, relocation-free code")
        image.section(obj, {}, sec, address, known, {})
