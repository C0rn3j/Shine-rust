#ifndef SHINE_ENGINE_PLAYER_LIMITS_H
#define SHINE_ENGINE_PLAYER_LIMITS_H

#include "console_variables.h"

extern "C" NetworkCvar g_cvar_new_game_test;

namespace PlayerLimits {
    enum { SpawnHealth = 100, Armor = 200, ProtectorHealth = 200, TestHealthAndArmor = 500 };

    static inline bool NewGameTestActive() {
        return g_cvar_new_game_test.integerValue == 0x1d9e2;
    }
}

#endif
