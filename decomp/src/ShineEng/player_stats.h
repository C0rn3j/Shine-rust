#ifndef SHINE_ENGINE_PLAYER_STATS_H
#define SHINE_ENGINE_PLAYER_STATS_H

// Networked CPlayerState::stats slots. Weapon indices refer to g_items.
namespace Stat {
    enum Slot {
        Health = 0,
        RequestedWeapon = 1,
        Weapon = 2,
        Armor = 4,
        MaxHealth = 5,
        WeaponMask = 7
    };
}

#endif
