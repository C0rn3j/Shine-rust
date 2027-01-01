#ifndef SHINE_ENGINE_BOT_DESTINATIONS_H
#define SHINE_ENGINE_BOT_DESTINATIONS_H

// CIdealObjective::moveTo selects the source of a direct movement target.
enum EMoveToType {
    MOVE_TO_NONE, MOVE_TO_TARG_POI, MOVE_TO_RPOINT, MOVE_TO_CARRYING,
    MOVE_TO_ENEMY, MOVE_TO_DEFENDED, MOVE_TO_TARGITEM
};

#endif
