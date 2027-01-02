#ifndef SHINE_ENGINE_BOT_COMBAT_MATH_H
#define SHINE_ENGINE_BOT_COMBAT_MATH_H

extern "C" unsigned g_aFastSqrtMantissaTable[];

#define DOT(a, b) ((a)[0] * (b)[0] + (a)[1] * (b)[1] + (a)[2] * (b)[2])
#define SUB(a, b, v)                                                                                         \
    do {                                                                                                     \
        (v)[0] = (a)[0] - (b)[0];                                                                            \
        (v)[1] = (a)[1] - (b)[1];                                                                            \
        (v)[2] = (a)[2] - (b)[2];                                                                            \
    } while (0)
#define COPY(a, v)                                                                                           \
    do {                                                                                                     \
        (v)[0] = (a)[0];                                                                                     \
        (v)[1] = (a)[1];                                                                                     \
        (v)[2] = (a)[2];                                                                                     \
    } while (0)

static inline float DistanceSq(float* a, float* b) {
    float v[3];
    SUB(a, b, v);
    return DOT(v, v);
}

// VC6/x86: use the same binary32 mantissa lookup and exponent adjustment as the engine.
static inline float Root(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

static inline void NormalizeFromSquare(float* v, float square) {
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    scale *= 1.5f - scale * scale * (square * 0.5f);
    if (scale) {
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

#endif
