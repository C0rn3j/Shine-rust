#ifndef SHINE_DECOMP_OGL_POW2_H
#define SHINE_DECOMP_OGL_POW2_H

static inline int RoundUpPowerOfTwoImpl(int value) {
    if (value <= 0) return 0;
    int bits = 0;
    int shift = 0;
    while (true) {
        if (value & 1) bits++;
        value >>= 1;
        if (value == 0) break;
        shift++;
    }
    if (bits > 1) shift++;
    return 1 << shift;
}

#endif
