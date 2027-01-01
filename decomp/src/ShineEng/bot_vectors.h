#ifndef SHINE_ENGINE_BOT_VECTORS_H
#define SHINE_ENGINE_BOT_VECTORS_H

static inline void CopyPosition(float* dst, const float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
}

static inline void ScaleVector(float* v, float scale) {
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
}

// Estimate the reciprocal length from the IEEE-754 bits and refine it once.
static inline float InverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);
}

static inline void NormalizeDirection(float* dir) {
    float scale = InverseLength(dir[2] * dir[2] + dir[1] * dir[1] + dir[0] * dir[0]);
    if (scale != 0) {
        dir[0] = scale * dir[0];
        dir[1] = scale * dir[1];
        dir[2] = scale * dir[2];
    }
}

// Projectile events keep the intermediate product for VC6's x87 load order.
static inline float ProjectileInverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    float first = half * scale;
    return scale * (1.5f - first * scale);
}

static inline void NormalizeProjectileDirection(float* dir) {
    float square = dir[2] * dir[2] + dir[1] * dir[1] + dir[0] * dir[0];
    float scale = ProjectileInverseLength(square);
    if (scale != 0) {
        dir[0] = scale * dir[0];
        dir[1] = scale * dir[1];
        dir[2] = scale * dir[2];
    }
}

extern "C" unsigned g_aFastSqrtMantissaTable[];

// Callers that need the original length use the engine's square-root table
// and divide by that result, leaving zero-length vectors untouched.
static inline float NormalizeAndGetLength(float* dir) {
    float square = dir[2] * dir[2] + dir[1] * dir[1] + dir[0] * dir[0];
    unsigned& bits = *(unsigned*)&square;
    float length = 0;
    if (bits) {
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        length = *(float*)&bits;
    }
    if (length == 0) return 0;
    ScaleVector(dir, 1 / length);
    return length;
}

#endif
