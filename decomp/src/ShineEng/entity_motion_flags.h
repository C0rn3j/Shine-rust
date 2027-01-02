#ifndef SHINE_ENGINE_ENTITY_MOTION_FLAGS_H
#define SHINE_ENGINE_ENTITY_MOTION_FLAGS_H

namespace EntityMotion {
    // CEntity::flags. FL_EXTERIOR_GAIN tells trajectory physics to take
    // the current velocity and origin as its new starting conditions.
    enum Flags {
        Grounded = 0x200, PartialGround = 0x400, NoKnockback = 0x40000,
        OnLadder = 0x100000, ExteriorGain = 0x2000000
    };
}

#endif
