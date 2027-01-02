#ifndef SHINE_ENGINE_PLAYER_POWERUPS_H
#define SHINE_ENGINE_PLAYER_POWERUPS_H

// Timed items store their expiration time in CPlayerState::powerups[ammoType].
namespace Powerup {
    enum Slot { Fatality = 6, Boomerang = 7, Protector = 8 };
    enum { Duration = 20, RegenInterval = 1, RegenAmount = 5 };
}

#endif
