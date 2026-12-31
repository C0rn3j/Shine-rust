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

extern int __cdecl UpdateNearestPaletteLookupGreenAxis(int restart);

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

} // extern "C"
