#ifndef SHINE_ENGINE_BOT_COMBAT_AMMO_H
#define SHINE_ENGINE_BOT_COMBAT_AMMO_H

#include "bot_inventory.h"
#include "ideal_classes.h"

// Only owned weapons contribute. Supersonic and Elektra have no term here.
static inline void AddLowAmmoBonus(CIdealOperationEntry* op, const CPlayerState* ps) {
    unsigned weapons = ps->stats[Stat::WeaponMask];
    float ammo = (float)(
        (int)((weapons >> WEAPON_GRENADE_LAUNCHER) & 1) * ps->ammo[Ammo::Grenades] * 7 +
        (int)((weapons >> WEAPON_RIFLE) & 1) * ps->ammo[Ammo::Slugs] * 8 +
        (int)((weapons >> WEAPON_ROCKET_LAUNCHER) & 1) * ps->ammo[Ammo::Rockets] * 10 +
        (int)((weapons >> WEAPON_HYPERBLASTER) & 1) * ps->ammo[Ammo::Cells] +
        (int)((weapons >> WEAPON_MACHINEGUN) & 1) * ps->ammo[Ammo::Bullets] +
        (int)((weapons >> WEAPON_SHOTGUN) & 1) * ps->ammo[Ammo::Shells]);
    if (ammo < 120) op->score += 120 - ammo;
}

static inline void ScoreActiveAmmo(CIdealOperationEntry* op, const CPlayerState* ps, unsigned usable,
                                   EWeaponId weapon, Ammo::Slot slot, int target, int weight, int unarmedBonus = 0) {
    if (ps->stats[Stat::Weapon] == weapon) {
        if (ps->ammo[slot] < target) op->score += (target - ps->ammo[slot]) * weight;
        if (unarmedBonus && !usable) op->score += unarmedBonus;
    }
}

#endif
