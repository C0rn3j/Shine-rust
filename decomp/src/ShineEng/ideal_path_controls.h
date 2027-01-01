#ifndef SHINE_ENGINE_IDEAL_PATH_CONTROLS_H
#define SHINE_ENGINE_IDEAL_PATH_CONTROLS_H

#include "ideal_classes.h"
#include "bot_movement.h"

// Keep separate writes through the objective: the release reloads its world
// pointer before setting each control bit.
static inline void RequestPathFollowing(CIdealObjective* obj, bool lookAtTarget = false) {
    obj->world->controlFlags |= BotMovement::LookAhead;
    if (lookAtTarget) obj->world->controlFlags |= BotMovement::LookAtTarget;
    obj->world->controlFlags |= BotMovement::FollowPath;
}

#endif
