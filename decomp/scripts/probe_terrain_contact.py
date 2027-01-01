"""Exercise the original terrain overlap query and its ShineEng leaf caller.

Requires Python Unicorn 2. Synthetic single-sector geometry, no game startup.
Only the imported _ftol is modeled, for the zero coordinates used here.
"""

import hashlib
import json
import struct
from pathlib import Path

from unicorn import UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_32, Uc
from unicorn.x86_const import (
    UC_X86_REG_EAX,
    UC_X86_REG_ECX,
    UC_X86_REG_EDX,
    UC_X86_REG_EIP,
    UC_X86_REG_ESP,
    UC_X86_REG_FP0,
    UC_X86_REG_FPCW,
    UC_X86_REG_FPSW,
    UC_X86_REG_FPTAG,
)


def image(target):
    root = Path(__file__).resolve().parents[1]
    config = json.loads((root / "config" / f"{target}_symbols.json").read_text())
    data = (root / config["binary"]).read_bytes()
    if hashlib.sha256(data).hexdigest() != config["sha256"]:
        raise ValueError(f"{target}: unexpected DLL hash")
    return data


def trial(
    name,
    outputs=3,
    depth=-2,
    old=None,
    edge=False,
    clip=True,
    caller=False,
    second=None,
):
    u = Uc(UC_ARCH_X86, UC_MODE_32)
    # In both verified PEs the initial code and data sections have RVA == file offset.
    for base, data in [
        (0x20000000, renderer[:0xAF000]),
        (0x10000000, engine[:0x19C000]),
    ]:
        u.mem_map(base, 0x500000)
        u.mem_write(base, data)
    u.mem_map(0x100000, 0x100000)

    def put(addr, fmt, *v):
        u.mem_write(addr, struct.pack("<" + fmt, *v))

    def get(addr, fmt):
        return struct.unpack("<" + fmt, u.mem_read(addr, struct.calcsize("<" + fmt)))

    terrain, array, sector, mesh, planes, faces = (
        0x110000,
        0x112000,
        0x113000,
        0x114000,
        0x115000,
        0x116000,
    )
    world, model, leaf = 0x120000, 0x121000, 0x122000
    point, box, op, od = world + 0x74, world + 0xF8, 0x103A9964, 0x103A9960
    # Leaf zero: no brushes and one auxiliary object with the real terrain vtable.
    put(world + 0x70, "I", 1)
    put(world + 0xB4, "I", model)
    put(world + 0xC4, "f", 1)
    put(model + 0x15C, "I", leaf)
    put(leaf + 0x3C, "II", 1, leaf + 0x80)
    put(leaf + 0x80, "I", terrain)
    put(0x103A995C, "I", 1)
    put(terrain, "I", 0x2008FF1C)
    put(terrain + 0x1C, "I", 1)
    put(terrain + 0x1040, "III", 1, array, 1)
    put(terrain + 0x10E0, "ff", 1, 1)
    put(array, "I", sector)
    put(sector + 4, "I", mesh)
    put(
        mesh,
        "6f6I",
        -64,
        -64,
        -64,
        64,
        64,
        64,
        planes,
        2,
        2,
        faces,
        1 + (second is not None),
        2,
    )
    # The origin projects to zero, and this box has support radius 32 on each axis.
    put(planes, "4fII", 0, 0, 1, -32 - depth, 0, 77)
    put(planes + 24, "4fII", 1, 0, 0, -64 if edge else -32 - (second or 0), 0, 99)
    put(faces, "III", 0, int(edge), 1)
    put(faces + 24, "II", 1, 0)
    put(box, "6f", -32, -32, -32, 32, 32, 32)
    put(box + 32, "3f", -32, -32, -32)
    for i in range(6):
        normal = [0.0] * 3
        normal[i // 2] = 1 if i % 2 else -1
        put(0x202145C0 + 20 * i, "4f", *normal, -100 if clip else 1)
    put(od, "fI", 1 if old is None else old, 0 if old is None else 0x123000)
    sp, stop = 0x1FF000, 0x100000
    put(
        sp,
        "5I",
        stop,
        0 if caller else box,
        point,
        op if outputs & 1 else 0,
        od if outputs & 2 else 0,
    )
    u.reg_write(UC_X86_REG_ECX, world if caller else terrain)
    u.reg_write(UC_X86_REG_ESP, sp)
    u.reg_write(UC_X86_REG_FPCW, 0x37F)
    u.reg_write(UC_X86_REG_FPTAG, 0xFFFF)

    def ftol(cpu, addr, size, ctx):
        # Both sector coordinates are exactly zero in these fixtures.
        sw = cpu.reg_read(UC_X86_REG_FPSW)
        top = (sw >> 11) & 7
        assert cpu.reg_read(UC_X86_REG_FP0 + top)[0] == 0
        cpu.reg_write(
            UC_X86_REG_FPTAG, cpu.reg_read(UC_X86_REG_FPTAG) | (3 << (2 * top))
        )
        cpu.reg_write(UC_X86_REG_FPSW, (sw & ~0x3800) | (((top + 1) & 7) << 11))
        cpu.reg_write(UC_X86_REG_EAX, 0)
        cpu.reg_write(UC_X86_REG_EDX, 0)
        esp = cpu.reg_read(UC_X86_REG_ESP)
        cpu.reg_write(UC_X86_REG_ESP, esp + 4)
        cpu.reg_write(UC_X86_REG_EIP, get(esp, "I")[0])

    u.hook_add(UC_HOOK_CODE, ftol, begin=0x2008B636, end=0x2008B636)
    u.emu_start(0x1012A490 if caller else 0x20028680, stop, count=5000)
    assert u.reg_read(UC_X86_REG_EIP) == stop
    d, p = get(od, "fI")
    result = get(world + 0xBC, "IIf") if caller else u.reg_read(UC_X86_REG_EAX)
    if p == 0x20214560:
        assert get(p + 18, "B")[0] == (
            99 if second is not None and second > depth else 77
        )
    if caller:
        assert get(0x103A9944, "I") == (1,)
    print(name, result, hex(p), d)
    return result, p, d


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    renderer = image("rendogl")
    engine = image("shineeng")
    contact = 0x20214560
    for outputs in range(3):
        assert trial("outputs=" + str(outputs), outputs) == (1, 0, 1)
    assert trial("both") == (0, contact, -2)
    assert trial("engine leaf", caller=True) == ((0, 0, 1), contact, -2)
    assert trial("edge rejected", edge=True) == (0, 0, 1)
    assert trial("clip rejected", clip=False) == (0, 0, 1)
    assert trial("threshold", depth=-32) == (0, 0, 1)
    assert trial("just above", depth=-31.5) == (0, contact, -31.5)
    assert trial("equal prior", old=-2) == (0, 0x123000, -2)
    assert trial("better prior", old=-1) == (0, 0x123000, -1)
    assert trial("worse prior", old=-3) == (0, contact, -2)
    assert trial("second face", second=-1) == (0, contact, -1)
    assert trial("touch", depth=0) == (0, contact, 0)
