#ifndef SHINE_ENGINE_ENTITY_CENTER_H
#define SHINE_ENGINE_ENTITY_CENTER_H

#include "factories/entity.h"

static inline void GetEntityBoundsCenter(const CEntity* entity, float* center) {
    center[0] = entity->maxs[0] + entity->mins[0];
    center[1] = entity->maxs[1] + entity->mins[1];
    center[2] = entity->maxs[2] + entity->mins[2];
    center[0] = entity->origin[0] + center[0] * 0.5f;
    center[1] = entity->origin[1] + center[1] * 0.5f;
    center[2] = entity->origin[2] + center[2] * 0.5f;
}

#endif
