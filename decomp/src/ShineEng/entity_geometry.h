#ifndef SHINE_ENGINE_ENTITY_GEOMETRY_H
#define SHINE_ENGINE_ENTITY_GEOMETRY_H

#include "world_collision.h"

struct MovementSphere {
    Vector3 center;
    float fields[2];
    float radius;
};
typedef char CheckMovementSphere[sizeof(MovementSphere) == 24 ? 1 : -1];

extern "C" MovementSphere g_boxCollisionSpheres[];
extern "C" Vector3 g_afSonicProbeDirections[];

#endif
