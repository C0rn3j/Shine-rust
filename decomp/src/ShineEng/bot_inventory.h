#ifndef SHINE_ENGINE_BOT_INVENTORY_H
#define SHINE_ENGINE_BOT_INVENTORY_H

#include "entity_client.h"
#include "ammo_slots.h"
#include "player_stats.h"
#include "weapon_bits.h"

static inline bool HasWeaponAndAmmo(const CPlayerState* ps, WeaponBit::Mask weapon,
                                    Ammo::Slot slot, int minimum) {
    return (ps->stats[Stat::WeaponMask] & weapon) && ps->ammo[slot] >= minimum;
}

#endif
