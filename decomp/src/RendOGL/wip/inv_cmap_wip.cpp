#include "ogl_types.h"

extern "C" {

extern int DAT_2057f4dc;
extern int DAT_2057f47c;
extern uchar* DAT_2057f508;
extern int DAT_2057f4d4;
extern int DAT_2057f4ec;
extern uint* DAT_2057f488;
extern uint DAT_2057f494;
extern uint DAT_2057f490;
extern int DAT_2057f480;

extern int DAT_2057f4b0;
extern int DAT_2057f498;
extern int DAT_2057f4c8;
extern int DAT_2057f4c4;
extern int DAT_2057f50c;
extern uint DAT_2057f4a0;

extern int DAT_2057f4e4;
extern int DAT_2057f514;
extern int DAT_2057f518;
extern int DAT_2057f4a8;
extern int DAT_2057f4bc;

int __cdecl UpdateNearestPaletteLookupRedAxis(void);
extern int DAT_2057f4d8;
extern int DAT_2057f4d0;
extern int DAT_2057f4cc;
void* __cdecl AllocateProcedurePixelsIfNonzero(int size);
void __cdecl FreeProcedurePixelsIfNonNull(void* ptr);
void __cdecl InitializePaletteDistanceGrid(uint* dist_buf, int rmax, int gmax, int bmax);

void __cdecl BuildPaletteNearestColorLookup(
    int colors, uchar* colormap, int rbits, int gbits, int bbits,
    uchar** out_rgbmap, uint* dist_buf)
{
    int rshift = 8 - rbits;
    int gshift = 8 - gbits;
    int bshift = 8 - bbits;
    DAT_2057f4d4 = 1 << rbits;
    DAT_2057f514 = 1 << gbits;
    DAT_2057f4bc = DAT_2057f4c4 = 1 << bbits;
    DAT_2057f4d8 = 1 << rshift;
    DAT_2057f4d0 = 1 << gshift;
    DAT_2057f4cc = 1 << bshift;
    DAT_2057f4dc = 1 << (rshift * 2);
    DAT_2057f4e4 = 1 << (gshift * 2);
    DAT_2057f4b0 = 1 << (bshift * 2);
    DAT_2057f480 = DAT_2057f4bc * DAT_2057f514;

    bool allocated = false;
    if (!dist_buf) {
        allocated = true;
        dist_buf = (uint*)AllocateProcedurePixelsIfNonzero(DAT_2057f4d4 * DAT_2057f514 * DAT_2057f4c4 * 4);
    }
    InitializePaletteDistanceGrid(dist_buf, DAT_2057f4d4, DAT_2057f514, DAT_2057f4c4);
    if (!*out_rgbmap) {
        *out_rgbmap = (uchar*)AllocateProcedurePixelsIfNonzero(DAT_2057f4d4 * DAT_2057f514 * DAT_2057f4c4);
    }

    for (DAT_2057f498 = 0; DAT_2057f498 < colors; DAT_2057f498++) {
        uchar* cp = colormap + DAT_2057f498 * 4;
        DAT_2057f4ec = cp[0] >> (rshift & 0xff);
        DAT_2057f518 = cp[1] >> (gshift & 0xff);
        DAT_2057f4c8 = cp[2] >> (bshift & 0xff);
        DAT_2057f490 = cp[0] - (DAT_2057f4ec * DAT_2057f4d8 + DAT_2057f4d8 / 2);
        DAT_2057f4a0 = cp[1] - (DAT_2057f518 * DAT_2057f4d0 + DAT_2057f4d0 / 2);
        int bdist = cp[2] - (DAT_2057f4c8 * DAT_2057f4cc + DAT_2057f4cc / 2);
        DAT_2057f494 = DAT_2057f490 * DAT_2057f490 + DAT_2057f4a0 * DAT_2057f4a0 + bdist * bdist;
        DAT_2057f47c = ((DAT_2057f4ec + 1) * DAT_2057f4dc - cp[0] * DAT_2057f4d8) * 2;
        DAT_2057f4a8 = ((DAT_2057f518 + 1) * DAT_2057f4e4 - cp[1] * DAT_2057f4d0) * 2;
        DAT_2057f50c = ((DAT_2057f4c8 + 1) * DAT_2057f4b0 - cp[2] * DAT_2057f4cc) * 2;
        DAT_2057f488 = dist_buf + DAT_2057f4ec * DAT_2057f480 + DAT_2057f518 * DAT_2057f4bc + DAT_2057f4c8;
        DAT_2057f508 = *out_rgbmap + DAT_2057f4ec * DAT_2057f480 + DAT_2057f518 * DAT_2057f4bc + DAT_2057f4c8;
        UpdateNearestPaletteLookupRedAxis();
    }

    if (allocated) {
        FreeProcedurePixelsIfNonNull(dist_buf);
    }
}

} // extern "C"
