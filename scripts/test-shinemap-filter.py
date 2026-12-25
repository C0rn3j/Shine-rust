#!/usr/bin/env python3
"""Compare synthetic facet hits to the original x86 in Unicorn (optional)."""
import hashlib
import math
import struct
import unittest

from ghidra_mcp import BINARIES, PROGRAMS

try:
    import unicorn as uc
    from unicorn.x86_const import UC_X86_REG_EIP, UC_X86_REG_ESP, UC_X86_REG_FPCW
except ImportError:
    uc = None


@unittest.skipUnless(uc and BINARIES["/ShineMap_v50.exe"].exists(), "requires Unicorn and ShineMap v50")
class FilterTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        image = BINARIES["/ShineMap_v50.exe"].read_bytes()
        if hashlib.sha256(image).hexdigest() != PROGRAMS["ShineMap_v50"]:
            raise ValueError("unexpected ShineMap.exe baseline")
        # This PE's .text, .rdata and initialized .data have file offset == RVA.
        cls.image = image[0x1000:0x6a000]

    def machine(self):
        cpu = uc.Uc(uc.UC_ARCH_X86, uc.UC_MODE_32)
        cpu.mem_map(0x401000, 0x69000, uc.UC_PROT_READ | uc.UC_PROT_EXEC)
        cpu.mem_write(0x401000, self.image)
        cpu.mem_map(0x100000, 0x100000, uc.UC_PROT_READ | uc.UC_PROT_WRITE)
        cpu.reg_write(UC_X86_REG_FPCW, 0x27f)

        def put(addr, fmt, *values):
            cpu.mem_write(addr, struct.pack("<" + fmt, *values))

        def call(entry, *args, cleanup=0):
            stack, stop = 0x1ff000, 0x401000
            put(stack, "I" * (len(args) + 1), stop, *args)
            cpu.reg_write(UC_X86_REG_ESP, stack)
            cpu.emu_start(entry, stop, count=10000)
            self.assertEqual(cpu.reg_read(UC_X86_REG_EIP), stop)
            self.assertEqual(cpu.reg_read(UC_X86_REG_ESP), stack + 4 + cleanup)

        return cpu, put, call

    def test_texture_selection(self):
        mat, texture, override = 0x182000, 0x186000, 0x187000
        for explicit in (0, override):
            cpu, put, call = self.machine()
            put(mat + 0x2164, "I", explicit)
            layer = mat + 0x60 + 7 * 0x3ec
            put(layer, "II", 1, override)
            put(layer + 4 + 0x130, "I", 1)  # lightmap
            put(layer + 4 + 2 * 0x134, "I", texture)
            call(0x43fca0, mat, cleanup=4)
            self.assertEqual(struct.unpack("<Iii", cpu.mem_read(mat + 0x2164, 12)),
                             (explicit or texture, 7, 2))
        cpu, put, call = self.machine()
        call(0x43fca0, mat, cleanup=4)
        self.assertEqual(struct.unpack("<Iii", cpu.mem_read(mat + 0x2164, 12)), (0, -1, -1))

    def test_projection(self):
        mat, facet, texture, surface, vertices = 0x182000, 0x185000, 0x186000, 0x187000, 0x188000
        for normalized in (0, 1):
            cpu, put, call = self.machine()
            put(mat + 0x2164, "I", texture)
            put(texture + 0x8c, "II", 32, 64)
            put(surface + 120, "I", normalized)
            points = [(0, 2, 0), (0, 0, 4), (8, 0, 0)]
            for i, (x, y, z) in enumerate(points):
                s, t = x/8 - z/4, y/2 + z/8
                put(vertices + 44*i, "5f", x, y, z, s if normalized else 32*s, t if normalized else 64*t)
            call(0x438b40, facet, vertices, vertices+44, vertices+88, surface, mat)
            self.assertEqual(struct.unpack("<8f", cpu.mem_read(facet + 132, 32)),
                             (0.125, 0, -0.25, 0, 0, 0.5, 0.125, 0))

    def test_projection_plane_through_origin(self):
        cpu, put, call = self.machine()
        mat, facet, texture, surface, vertices = 0x182000, 0x185000, 0x186000, 0x187000, 0x188000
        put(mat + 0x2164, "I", texture)
        put(texture + 0x8c, "II", 32, 64)
        put(surface + 120, "I", 1)
        for i, (x, y) in enumerate([(0, 0), (1, 0), (0, 1)]):
            put(vertices + 44*i, "5f", x, y, 0, x, y)
        call(0x438b40, facet, vertices, vertices+44, vertices+88, surface, mat)
        for offset in (132, 148):
            x, y, z, bias = struct.unpack("<4f", cpu.mem_read(facet + offset, 16))
            self.assertTrue(all(map(math.isnan, (x, y, z))))
            self.assertEqual(bias, 0)

    def hit(self, mode, *, pixel=False, scale=1, normalize=False, alpha=None,
            surf=(0, 0, 0), flare=None, missing=False, uv=(-0.25, 1.75),
            start=2, x=0, repeat=1):
        cpu, put, call = self.machine()
        scratch, result, mat = 0x100000, 0x181000, 0x182000
        facet, texture, pixels = 0x185000, 0x186000, 0x187000
        put(scratch, "6f", x, 0, start, x, 0, -2)
        put(scratch + 0x8001c, "I", result)
        put(result, "3f12xfI", 1, 0.5, 0.25, 1, 0)
        # z=0 square with outward edge normals and constant projected UV.
        put(facet, "4fI", 0, 0, 1, 0, 4)
        put(facet + 20, "16f", 1, 0, 0, 1, -1, 0, 0, 1, 0, 1, 0, 1, 0, -1, 0, 1)
        put(facet + 144, "f12xf", *uv)
        put(mat + 0x2118, "3f", *surf)
        put(mat + 0x2150, "IIfIII", mode, 0, scale, normalize, pixel, 0 if missing else texture)
        if alpha is not None:
            put(mat + 0x434, "I3xB", 11, alpha)
        if flare is not None:
            put(mat + 0x2050, "II4x3f", mat, flare, 0.2, 0.4, 0.6)
        put(texture + 0x8c, "II3f8xI", 2, 2, 0.25, 0.5, 1, pixels)
        put(pixels, "16B", 255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 64, 128, 32, 128)
        for _ in range(repeat):
            call(0x43a230, scratch, mat, facet)
        return struct.unpack("<3f12xfI", cpu.mem_read(result, 32))

    def check(self, expected, mode, fraction=1, **options):
        values = self.hit(mode, **options)
        for got, want in zip(values, (*expected, fraction, 0)):
            self.assertAlmostEqual(got, want, places=6)

    def test_intersection(self):
        self.check((0, 0, 0), 0, fraction=0.475)
        self.check((0, 0, 0), 1, missing=True)
        self.check((1, 0.5, 0.25), 0, start=0.99)
        self.check((0, 0, 0), 0, start=1, fraction=0.3)
        self.check((1, 0.5, 0.25), 0, x=1.11)
        self.check((0, 0, 0), 0, x=1.09, fraction=0.475)

    def test_uniform_color(self):
        self.check((0.5, 0.5, 0.5), 1, scale=2)
        self.check((0.25, 0.25, 0.25), 1, flare=2)
        self.check((0.2, 0.2, 0.15), 1, flare=1)
        self.check((1, 0.5, 0.25), 1, flare=3)
        self.check((0, 0.5, 0), 1, flare=1, surf=(0, 0.5, 0), normalize=True)
        self.check((0.0625, 0.125, 0.25), 1, repeat=2)

    def test_pixel(self):
        self.check((64/255, 64/255, 8/255), 1, pixel=True)
        self.check((1, 0, 0), 1, pixel=True, uv=(-1, 2))
        self.check((0, 0.5, 0), 1, pixel=True, uv=(-0.25, 0))
        self.check((0, 0, 0.25), 1, pixel=True, uv=(0, -0.25))
        self.check((0, 0, 0), 2, pixel=True, scale=2)
        weight = 1 - (128/255) * (204/255)
        self.check((weight, weight/2, weight/4), 2, pixel=True, alpha=204)
        self.check((weight/2, weight/2, weight/16), 3, pixel=True, alpha=204, normalize=True)


if __name__ == "__main__":
    unittest.main()
