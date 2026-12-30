#include "startup.h"

extern CServer g_server;
extern "C" __declspec(dllimport) int __cdecl rand();
extern "C" double __cdecl sqrt(double);
#pragma intrinsic(sqrt)

static inline float RandomFraction() {
    return (float)((rand() & 32767) / 32767.0f);
}

static inline void Normalize(float v[3]) {
    float length = (float)sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (length) {
        float inverse = 1.0f / length;
        v[0] *= inverse;
        v[1] *= inverse;
        v[2] *= inverse;
    }
}

static inline void Scale(float v[3], float factor) {
    v[0] *= factor;
    v[1] *= factor;
    v[2] *= factor;
}

CEntity* CEntity::SpawnDebrisOrProjectile(char* name, int speed, int, float* source) {
    enum { FL_ONGROUND = 0x200 };
    CEntity* piece = g_server.ServerAllocateIndexedObjectByType(0x16, 0, 0);
    piece->className = name;
    float direction[3], size[3], spread[3];
    size[0] = maxs[0] - mins[0];
    size[1] = maxs[1] - mins[1];
    size[2] = maxs[2] - mins[2];
    // Both passes consume random numbers. The first uses X for all axes
    // and reduces wide spans before the second replaces the coordinates.
    for (int i = 0; i < 3; ++i) {
        if (size[i] > 16) {
            size[i] -= 16;
            piece->origin[i] = RandomFraction() * size[i] + origin[0] + mins[0] + 8;
        } else {
            piece->origin[i] = RandomFraction() * size[i] + origin[0] + mins[0];
        }
    }
    piece->origin[0] = RandomFraction() * size[0] + mins[0] + origin[0];
    piece->origin[1] = RandomFraction() * size[1] + mins[1] + origin[1];
    piece->origin[2] = RandomFraction() * size[2] + mins[2] + origin[2];
    piece->OnSpawn();
    piece->velocity[0] = velocity[0];
    piece->velocity[1] = velocity[1];
    piece->velocity[2] = velocity[2];
    direction[0] = origin[0] - source[0];
    direction[1] = origin[1] - source[1];
    direction[2] = origin[2] - source[2];
    Normalize(direction);
    Scale(direction, (float)speed);
    if (flags & FL_ONGROUND) {
        spread[0] = RandomFraction() * 8 - 4;
        spread[1] = RandomFraction() * 8 - 4;
        spread[2] = RandomFraction() * 8;
    } else {
        spread[0] = RandomFraction() * 8 - 4;
        spread[1] = RandomFraction() * 8 - 4;
        spread[2] = RandomFraction() * 10 - 2;
    }
    Scale(spread, (float)(speed + 8));
    spread[0] += direction[0];
    spread[1] += direction[1];
    spread[2] += direction[2];
    piece->velocity[0] += spread[0];
    piece->velocity[1] += spread[1];
    piece->velocity[2] += spread[2];
    return piece;
}
