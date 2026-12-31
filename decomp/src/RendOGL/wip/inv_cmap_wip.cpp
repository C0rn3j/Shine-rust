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
extern int DAT_2057f4f0;
extern uint* DAT_2057f4b4;
extern uchar* DAT_2057f504;
extern int DAT_2057f480;

extern int DAT_2057f4b0;
extern int DAT_2057f498;
extern int DAT_2057f4c8;
extern int DAT_2057f4c4;
extern int DAT_2057f50c;
extern int DAT_2057f4f4;
extern int DAT_2057f4a4;
extern int DAT_2057f500;
extern uint DAT_2057f4a0;
extern int DAT_2057f484;
extern uint* DAT_2057f49c;
extern uchar* DAT_2057f510;

extern int DAT_2057f4e4;
extern int DAT_2057f514;
extern int DAT_2057f518;
extern int DAT_2057f4a8;
extern int DAT_2057f4c0;
extern int DAT_2057f4b8;
extern int DAT_2057f48c;
extern int DAT_2057f4f8;
extern int DAT_2057f4ac;
extern int DAT_2057f4bc;
extern uint* DAT_2057f4e0;
extern uchar* DAT_2057f4e8;
extern uint DAT_2057f4fc;

int __cdecl UpdateNearestPaletteLookupGreenAxis(int restart);
int __cdecl UpdateNearestPaletteLookupBlueAxis(int restart);
extern int DAT_2057f4d8;
extern int DAT_2057f4d0;
extern int DAT_2057f4cc;
void* __cdecl AllocateProcedurePixelsIfNonzero(int size);
void __cdecl FreeProcedurePixelsIfNonNull(void* ptr);
void __cdecl InitializePaletteDistanceGrid(uint* dist_buf, int rmax, int gmax, int bmax);


int __cdecl UpdateNearestPaletteLookupRedAxis(void) {
    int rxx_step = DAT_2057f4dc * 2;
    int detect = 0;

    DAT_2057f490 = DAT_2057f494;
    DAT_2057f4f0 = DAT_2057f47c;
    DAT_2057f4b4 = DAT_2057f488;
    DAT_2057f504 = DAT_2057f508;

    int i;
    int first;
    for (i = DAT_2057f4ec, first = 1; i < DAT_2057f4d4; ++i, first = 0) {
        if (UpdateNearestPaletteLookupGreenAxis(first)) {
            detect = 1;
        } else if (detect) {
            break;
        }
        DAT_2057f4b4 += DAT_2057f480;
        DAT_2057f490 += DAT_2057f4f0;
        DAT_2057f4f0 += rxx_step;
        DAT_2057f504 += DAT_2057f480;
    }

    DAT_2057f4f0 = DAT_2057f47c - rxx_step;
    DAT_2057f504 = DAT_2057f508 - DAT_2057f480;
    DAT_2057f490 = DAT_2057f494 - DAT_2057f4f0;
    DAT_2057f4b4 = DAT_2057f488 - DAT_2057f480;

    for (i = DAT_2057f4ec - 1, first = 1; i >= 0; --i, first = 0) {
        if (UpdateNearestPaletteLookupGreenAxis(first)) {
            detect = 1;
        } else if (detect) {
            break;
        }
        DAT_2057f4b4 -= DAT_2057f480;
        DAT_2057f504 -= DAT_2057f480;
        DAT_2057f4f0 -= rxx_step;
        DAT_2057f490 -= DAT_2057f4f0;
    }

    return detect;
}

int __cdecl UpdateNearestPaletteLookupBlueAxis(int restart) {
    int bxx_step = DAT_2057f4b0 * 2;
    int cindex = DAT_2057f498;

    if (restart) {
        DAT_2057f500 = DAT_2057f4c8;
        DAT_2057f4a4 = DAT_2057f4c4 - 1;
        DAT_2057f4f4 = 0;
        DAT_2057f484 = DAT_2057f50c;
    }

    int i = DAT_2057f500;
    uint dist = DAT_2057f4a0;
    int xx = DAT_2057f484;
    uint* dp = DAT_2057f49c;
    uchar* rgb = DAT_2057f510;
    int bmax = DAT_2057f4a4;

    restart = 0;

    for (; i <= bmax; ++i) {
        if (*dp > dist) {
            if (i > DAT_2057f500) {
                DAT_2057f500 = i;
                DAT_2057f49c = dp;
                DAT_2057f510 = rgb;
                DAT_2057f4a0 = dist;
                DAT_2057f484 = xx;
            }
            restart = 1;
            break;
        }
        ++dp;
        dist += xx;
        ++rgb;
        xx += bxx_step;
    }

    if (restart) {
        for (; i <= bmax; ++i) {
            if (*dp <= dist) break;
            *dp = dist;
            *rgb = (uchar)cindex;
            ++dp;
            dist += xx;
            ++rgb;
            xx += bxx_step;
        }
    }

    int bmin = DAT_2057f4f4;
    i = DAT_2057f500 - 1;
    xx = DAT_2057f484 - bxx_step;
    rgb = DAT_2057f510 - 1;
    dist = DAT_2057f4a0 - xx;
    dp = DAT_2057f49c - 1;

    if (!restart) {
        for (; i >= bmin; --i) {
            if (*dp > dist) {
                restart = 1;
                DAT_2057f500 = i;
                DAT_2057f49c = dp;
                DAT_2057f510 = rgb;
                DAT_2057f4a0 = dist;
                DAT_2057f484 = xx;
                break;
            }
            xx -= bxx_step;
            --dp;
            --rgb;
            dist -= xx;
        }
    }

    if (restart) {
        for (; i >= bmin; --i) {
            if (*dp <= dist) break;
            *dp = dist;
            *rgb = (uchar)cindex;
            xx -= bxx_step;
            --dp;
            --rgb;
            dist -= xx;
        }
    }

    return restart;
}

int __cdecl UpdateNearestPaletteLookupGreenAxis(int restart) {
    int ginc = DAT_2057f4e4;
    int gxx_step = ginc * 2;
    int detect = 0;

    if (restart) {
        DAT_2057f4b8 = DAT_2057f518; DAT_2057f48c = 0; DAT_2057f4c0 = DAT_2057f514 - 1; DAT_2057f4f8 = DAT_2057f4a8;
    }

    int i = DAT_2057f4b8;
    DAT_2057f4e8 = DAT_2057f504;
    DAT_2057f510 = DAT_2057f4e8;
    DAT_2057f4ac = DAT_2057f4f8;
    DAT_2057f4fc = DAT_2057f490;
    DAT_2057f4a0 = DAT_2057f4fc;
    DAT_2057f4e0 = DAT_2057f4b4;
    DAT_2057f49c = DAT_2057f4e0;

    int first = 1;
    while (i <= DAT_2057f4c0) {
        if (UpdateNearestPaletteLookupBlueAxis(first)) {
            if (!detect) {
                if (i > DAT_2057f4b8) {
                    DAT_2057f4b4 = DAT_2057f4e0;
                    DAT_2057f4b8 = i;
                    DAT_2057f504 = DAT_2057f4e8;
                    DAT_2057f490 = DAT_2057f4fc;
                    DAT_2057f4f8 = DAT_2057f4ac;
                }
                detect = 1;
            }
        } else if (detect) {
            break;
        }
        i++;
        DAT_2057f49c += DAT_2057f4bc;
        DAT_2057f4e0 += DAT_2057f4bc;
        DAT_2057f510 += DAT_2057f4bc;
        DAT_2057f4e8 += DAT_2057f4bc;
        DAT_2057f4a0 += DAT_2057f4ac;
        DAT_2057f4fc += DAT_2057f4ac;
        DAT_2057f4ac += gxx_step;
        first = 0;
    }

    DAT_2057f4ac = DAT_2057f4f8 - gxx_step;
    DAT_2057f4fc = DAT_2057f490 - DAT_2057f4ac;
    DAT_2057f4a0 = DAT_2057f4fc;
    DAT_2057f4e0 = DAT_2057f4b4 - DAT_2057f4bc;
    DAT_2057f49c = DAT_2057f4e0;
    DAT_2057f4e8 = DAT_2057f504 - DAT_2057f4bc;
    DAT_2057f510 = DAT_2057f4e8;
    i = DAT_2057f4b8 - 1;

    first = 1;
    while (i >= DAT_2057f48c) {
        if (UpdateNearestPaletteLookupBlueAxis(first)) {
            if (!detect) {
                DAT_2057f4b4 = DAT_2057f4e0;
                DAT_2057f4b8 = i;
                DAT_2057f504 = DAT_2057f4e8;
                DAT_2057f490 = DAT_2057f4fc;
                DAT_2057f4f8 = DAT_2057f4ac;
                detect = 1;
            }
        } else if (detect) {
            break;
        }
        DAT_2057f4ac -= gxx_step;
        i--;
        DAT_2057f49c -= DAT_2057f4bc;
        DAT_2057f4e0 -= DAT_2057f4bc;
        DAT_2057f510 -= DAT_2057f4bc;
        DAT_2057f4e8 -= DAT_2057f4bc;
        DAT_2057f4a0 -= DAT_2057f4ac;
        DAT_2057f4fc -= DAT_2057f4ac;
        first = 0;
    }

    return detect;
}

void __cdecl BuildPaletteNearestColorLookup(
    int colors, uchar* colormap, int rbits, int gbits, int bbits,
    uchar** out_rgbmap, uint* dist_buf)
{
    int gshift = 8 - gbits;
    int rshift = 8 - rbits;
    int bshift = 8 - bbits;
    DAT_2057f4d4 = 1 << rbits;
    DAT_2057f514 = 1 << gbits;
    DAT_2057f4bc = 1 << bbits;
    DAT_2057f4c4 = DAT_2057f4bc;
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
        dist_buf = (uint*)AllocateProcedurePixelsIfNonzero(DAT_2057f4d4 * DAT_2057f480 * 4);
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
        int offset = DAT_2057f4ec * DAT_2057f480 + DAT_2057f518 * DAT_2057f4bc + DAT_2057f4c8;
        DAT_2057f488 = dist_buf + offset;
        DAT_2057f508 = *out_rgbmap + offset;
        UpdateNearestPaletteLookupRedAxis();
    }

    if (allocated) {
        FreeProcedurePixelsIfNonNull(dist_buf);
    }
}

} // extern "C"
