#ifndef SHINE_ENGINE_BOT_OBSTACLES_H
#define SHINE_ENGINE_BOT_OBSTACLES_H

namespace BotMovement {
    // StepBotNavigationPath passes this mode to CheckBotNavigationObstacleAndTrace.
    enum NavigationObstacle { NoObstacle, BlockedTrace, NearDrop, MidpointDrop, LadderBlock, JumpClearance };
}

#endif
