#ifndef SHINE_ENGINE_BOT_MOVEMENT_H
#define SHINE_ENGINE_BOT_MOVEMENT_H

// Include only in movement units. Even unused declarations in bot_path.h
// or ideal_classes.h can change VC6 instruction order in other callers.
struct CWaypointTargetDescriptor;
void GetTargetDescriptorPosition(float* out, CWaypointTargetDescriptor* target);

// CIdealObjective::moveTo selects the source of a direct movement target.
enum EMoveToType {
    MOVE_TO_NONE, MOVE_TO_TARG_POI, MOVE_TO_RPOINT, MOVE_TO_CARRYING,
    MOVE_TO_ENEMY, MOVE_TO_DEFENDED, MOVE_TO_TARGITEM
};

// CWaypointTargetDescriptor::type is a byte. The debug dump prints these names.
enum ChangeType {
    CHANGE_BY_RPOINT, CHANGE_BY_ENVPOINT, CHANGE_BY_POINT, CHANGE_BY_GROUNDOBJ,
    CHANGE_BY_POINT_AND_FLY, CHANGE_BY_MGM_LINK, CHANGE_BY_MGM_FRAME,
    CHANGE_BY_POINT_AND_JUMP, CHANGE_BY_GETTING_UP, CHANGE_BY_POINT_AND_ROCKETJUMP,
    CHANGE_BY_REBUILD_TRACE
};

namespace BotMovement {
    // The same bit can mean different things on the entity and its AI world.
    enum EntityFlags { Grounded = 0x200, PartialGround = 0x400, OnLadder = 0x100000 };
    enum WaypointType { Ladder = 7 };
    enum MotionFlags { Airborne = 8, AirLatch = 16 };

    enum ControlFlags {
        MoveEnemy = 0x80, MoveObjective = 0x100, FollowPath = 0x200,
        Descending = 0x400, FaceLadder = 0x800,
        AimEnemy = 0x4000, AimPoint = 0x8000, LookAhead = 0x10000,
        RocketJump = 0x100000, PreviousRocketJump = 0x200000, RocketJumpTwoFramesAgo = 0x400000
    };

    enum CommandButtons {
        ForwardButton = 4, BackButton = 8, LeftButton = 64, RightButton = 128,
        SpeedButton = 0x200, JumpButton = 0x800, AttackButton = 0x1000,
        UpButton = 0x2000, DownButton = 0x4000, Weapon0Button = 0x8000
    };
}

#endif
